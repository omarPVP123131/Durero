//! `durero` — el binario del documento verificado (versión: `Cargo.toml`).
//!
//!   durero informe.dur            → verifica, evalúa contratos → HTML + PDF
//!   durero informe.dur --html     → solo HTML
//!   durero informe.dur --no-pdf   → sin PDF
//!   durero informe.dur --out dir  → directorio de salida
//!
//! Pipeline (crates): doc (parse) → synth (módulo Ábada + mapa de spans)
//! → verify (Ábada in-process, oráculo, contratos, re-mapeo E0xxx → .dur)
//! → pdf/HTML (los números son los demostrados; nunca transcripción a mano).

mod ci;
mod epub;
mod fmt;
mod highlight;
mod html;
pub(crate) use html::{
    decimal_widths, html_decimal_cell, html_escape, inline_html, math_html, Ctx, CSS,
};
mod lsp;
mod output;
mod serve;
mod template_assets;
mod watch;

use durero_doc as doc;
use durero_synth as synth;
use durero_template as template;
use durero_template::Value;
use durero_verify as verify;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const EXIT_OK: i32 = 0;
const EXIT_DOCUMENT: i32 = 1;
const DIAGNOSTICS_JSON: &str = include_str!("../../../docs/diagnostics.json");
const DIAGNOSTICS_REFERENCE: &str = include_str!("../../../docs/DIAGNOSTICS.md");
const EXIT_USAGE: i32 = 2;
const EXIT_IO: i32 = 3;
const TEMPLATE_FONT_OUTPUTS: [(&str, &str, &str); 4] = [
    ("font.body", "fonts/durero-font-body.ttf", "DureroBody"),
    (
        "font.heading",
        "fonts/durero-font-heading.ttf",
        "DureroHeading",
    ),
    (
        "font.caption",
        "fonts/durero-font-caption.ttf",
        "DureroCaption",
    ),
    ("font.mono", "fonts/durero-font-mono.ttf", "DureroMono"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Human,
    Json,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let trace_values = args.iter().any(|a| a == "--trace-valores");
    let verification_report = args.iter().any(|a| a == "--informe-verificacion");
    if verification_report
        && [
            "serve",
            "watch",
            "init",
            "fmt",
            "pdfinfo",
            "lsp",
            "diagnostics",
            "--version",
            "-V",
        ]
        .contains(&args.first().map(String::as_str).unwrap_or(""))
    {
        eprintln!("durero: --informe-verificacion solo aplica al generar un PDF directamente");
        std::process::exit(EXIT_USAGE);
    }
    let template_file = args
        .iter()
        .position(|a| a == "--template-file")
        .and_then(|i| args.get(i + 1))
        .filter(|value| !value.starts_with("--"))
        .map(PathBuf::from);
    if args.iter().any(|a| a == "--template-file") && template_file.is_none() {
        eprintln!("durero: --template-file requiere la ruta de un archivo .durt");
        std::process::exit(EXIT_USAGE);
    }
    if template_file
        .as_ref()
        .is_some_and(|path| path.extension().and_then(|ext| ext.to_str()) != Some("durt"))
    {
        eprintln!("durero: --template-file solo admite archivos con extensión .durt");
        std::process::exit(EXIT_USAGE);
    }
    let output_format = match args.iter().position(|a| a == "--format") {
        Some(i) => match args.get(i + 1).map(String::as_str) {
            Some("human") => OutputFormat::Human,
            Some("json") => OutputFormat::Json,
            _ => {
                eprintln!("durero: --format requiere human o json");
                std::process::exit(EXIT_USAGE);
            }
        },
        None => OutputFormat::Human,
    };
    if output_format == OutputFormat::Json && args.iter().any(|a| a == "--typography-report") {
        eprintln!("durero: --typography-report no se combina con --format json");
        std::process::exit(EXIT_USAGE);
    }
    let theme_explicit = args.iter().any(|arg| arg == "--theme");
    let theme = args
        .iter()
        .position(|a| a == "--theme")
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
        .unwrap_or("light");
    let page_size_arg = args
        .iter()
        .position(|a| a == "--page-size")
        .and_then(|i| args.get(i + 1))
        .map(|s| s.to_ascii_uppercase());
    if args.iter().any(|a| a == "--page-size") && page_size_arg.is_none() {
        eprintln!("durero: --page-size requiere A4, A5 o B5");
        std::process::exit(EXIT_USAGE);
    }
    if let Some(size) = &page_size_arg {
        if !["A4", "A5", "B5"].contains(&size.as_str()) {
            eprintln!(
                "durero: tamaño de página desconocido '{}'; usa A4, A5 o B5",
                size
            );
            std::process::exit(EXIT_USAGE);
        }
    }
    let page_size = page_size_arg.as_deref();
    let margin = args
        .iter()
        .position(|a| a == "--margin")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<f64>().ok());
    if args.iter().any(|a| a == "--margin") && margin.is_none() {
        eprintln!("durero: --margin requiere un número de puntos (entre 1 y 200)");
        std::process::exit(EXIT_USAGE);
    }
    if let Some(m) = margin {
        if !(1.0..=200.0).contains(&m) {
            eprintln!("durero: margen fuera de rango (usa 1–200 pt)");
            std::process::exit(EXIT_USAGE);
        }
    }
    if theme != "light" && theme != "dark" {
        eprintln!("durero: tema desconocido '{}'; usa light o dark", theme);
        std::process::exit(EXIT_USAGE);
    }
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        eprintln!(
            concat!("durero ", env!("CARGO_PKG_VERSION"), " — documentos verificados\n\n\
             uso: durero <archivo.dur> [--html | --no-pdf | --epub] [--out <dir>] [--template-file <archivo.durt>]\n\
             flags: --check · --stats · --timings · --trace-valores · --informe-verificacion · --typography-report · --format human|json · --embed · --no-color · --theme light|dark · --page-size A4|A5|B5 · --margin <pt>\n\
             · --ttf <fuente.ttf>   incrusta un subconjunto de la fuente en el PDF\n\
             · --template-file <archivo.durt>   valida y carga una plantilla personalizada\n\
             otros: durero init [dir] · durero check|fmt|watch|serve <archivo.dur> · durero diagnostics [--format json] · durero lsp · durero pdfinfo <archivo.pdf> [--tounicode] · durero --version\n\n\
             · calc … end   bloque de cálculo: Ábada literal (RFC-0003), sin azúcar\n\
             · assert …     contrato editorial: si es falso NO se emite el documento\n\
             · {{nombre}}     interpolación de un valor verificado\n\
             · {{nombre:,}}   el mismo valor con separador de miles\n\
             · section / subsection / subsubsection   encabezados\n\
             · title / author / date   información del documento\n\
             · - item  ·  1. item  ·  table … end   listas y tablas\n\
             · figure … end   flotante con caption/source/alt/width y rótulo «Figura N.»\n\
             · [^texto]   nota al pie (se numera y cae en su página)\n\
             · template article|magazine|apa|ieee|book|slides|poster-a0|poster-a1|letter|memo   plantilla editorial\n\
             La especificación: docs/SPEC.md · la gramática: grammar.ebnf")
        );
        std::process::exit(if args.is_empty() { EXIT_USAGE } else { EXIT_OK });
    }
    if template_file.is_some()
        && ["init", "fmt", "pdfinfo", "lsp", "--version", "-V"].contains(&args[0].as_str())
    {
        eprintln!("durero: --template-file solo se usa al compilar o verificar un .dur");
        std::process::exit(EXIT_USAGE);
    }
    if args[0] == "--format" {
        eprintln!("durero: coloca --format después del comando o archivo");
        std::process::exit(EXIT_USAGE);
    }
    if output_format == OutputFormat::Json
        && ["--version", "-V", "--help", "-h"].contains(&args[0].as_str())
    {
        eprintln!("durero: --format json solo aplica a compilación, check y pdfinfo");
        std::process::exit(EXIT_USAGE);
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!(
            "durero {} — documentos verificados",
            env!("CARGO_PKG_VERSION")
        );
        std::process::exit(EXIT_OK);
    }
    if trace_values && ["diagnostics", "pdfinfo", "init", "fmt", "lsp"].contains(&args[0].as_str())
    {
        eprintln!("durero: --trace-valores solo aplica al compilar, check, watch o serve un documento .dur");
        std::process::exit(EXIT_USAGE);
    }
    if args[0] == "diagnostics" {
        let valid_args = args.len() == 1
            || (args.len() == 3
                && args[1] == "--format"
                && ["human", "json"].contains(&args[2].as_str()));
        if !valid_args || template_file.is_some() {
            eprintln!("uso: durero diagnostics [--format human|json]");
            std::process::exit(EXIT_USAGE);
        }
        match output_format {
            OutputFormat::Human => print!("{DIAGNOSTICS_REFERENCE}"),
            OutputFormat::Json => print!("{DIAGNOSTICS_JSON}"),
        }
        std::process::exit(EXIT_OK);
    }
    if args[0] == "pdfinfo" {
        let tounicode = args.iter().any(|a| a == "--tounicode");
        std::process::exit(cmd_pdfinfo(pdfinfo_path(&args), tounicode, output_format));
    }
    // HER-03: `durero check x.dur` es alias de `durero x.dur --check` (verifica
    // y no emite artefactos). Sin archivo, error de uso.
    if args[0] == "check" {
        if args.len() < 2 || args[1].starts_with("--") {
            eprintln!("uso: durero check <archivo.dur>");
            std::process::exit(EXIT_USAGE);
        }
        let mut a: Vec<String> = vec![args[1].clone(), "--check".to_string()];
        a.extend(args[2..].iter().cloned());
        let code = run(
            &a[0],
            a.iter().any(|x| x == "--html"),
            a.iter().any(|x| x == "--no-pdf"),
            true,
            a.iter().any(|x| x == "--timings"),
            a.iter().any(|x| x == "--stats"),
            a.iter().any(|x| x == "--typography-report"),
            a.iter().any(|x| x == "--trace-valores"),
            a.iter().any(|x| x == "--informe-verificacion"),
            a.iter().any(|x| x == "--embed"),
            use_color(&a),
            a.iter()
                .position(|x| x == "--out")
                .and_then(|i| a.get(i + 1))
                .map(PathBuf::from),
            a.iter()
                .position(|x| x == "--ttf")
                .and_then(|i| a.get(i + 1))
                .map(PathBuf::from),
            template_file.clone(),
            a.iter().any(|x| x == "--epub"),
            a.iter()
                .position(|x| x == "--theme")
                .and_then(|i| a.get(i + 1))
                .map(String::as_str)
                .unwrap_or("light"),
            a.iter().any(|x| x == "--theme"),
            a.iter()
                .position(|x| x == "--page-size")
                .and_then(|i| a.get(i + 1))
                .map(|s| s.to_ascii_uppercase())
                .as_deref(),
            a.iter()
                .position(|x| x == "--margin")
                .and_then(|i| a.get(i + 1))
                .and_then(|s| s.parse::<f64>().ok()),
            output_format,
        );
        std::process::exit(code);
    }
    if output_format == OutputFormat::Json
        && ["init", "serve", "watch", "fmt", "lsp"].contains(&args[0].as_str())
    {
        eprintln!("durero: --format json solo aplica a compilación, check y pdfinfo");
        std::process::exit(EXIT_USAGE);
    }
    // HER-12..15: `durero lsp` — servidor LSP sobre stdio (JSON-RPC 2.0).
    if args[0] == "lsp" {
        std::process::exit(lsp::serve());
    }
    // HER-06: `durero init [dir]` — proyecto nuevo con un documento de partida.
    if args[0] == "init" {
        let dir = args
            .get(1)
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("durero: no se pudo crear {}: {}", dir.display(), e);
            std::process::exit(EXIT_IO);
        }
        let main = dir.join("main.dur");
        if main.exists() {
            eprintln!("durero: {} ya existe (no se sobrescribe)", main.display());
            std::process::exit(EXIT_USAGE);
        }
        let doc_src = r#"title Documento sin título

section Primera sección

calc
unit USD;

type Base = Decimal<10, 2>[USD] where 0.00 .. 5000000.00;
type Tasa = Decimal<3, 2>       where 0.00 .. 1.00;
type Total = Decimal<12, 2>[USD] where 0.00 .. 99999999.99;

const base : Base = 1250.00;
const iva  : Tasa = 0.16;

function total() -> Total is
begin
    return (base * (1.00 + iva))'round(2, half_even);
end total;
end

El total con IVA es {total} sobre una base de {base}.

assert total > 0.00
"#;
        if let Err(e) = std::fs::write(&main, doc_src) {
            eprintln!("durero: no se pudo escribir {}: {}", main.display(), e);
            std::process::exit(EXIT_IO);
        }
        let readme = dir.join("README.md");
        if !readme.exists() {
            let _ = std::fs::write(
                &readme,
                "# Mi documento\n\nCompila con `durero main.dur --out out` (genera PDF y HTML).\nVerifica sin emitir con `durero check main.dur`.\n",
            );
        }
        println!(
            "[ok] proyecto creado en {}: main.dur (compila con `durero main.dur --out out`)",
            dir.display()
        );
        std::process::exit(0);
    }
    // HER-11: `durero serve <doc.dur> [--port N] [--interval ms] [--out dir]`
    if args[0] == "serve" {
        let path = match args.get(1) {
            Some(p) if !p.starts_with("--") => p.clone(),
            _ => {
                eprintln!("uso: durero serve <archivo.dur> [--port <puerto>] [--interval <ms>] [--out <dir>]");
                std::process::exit(EXIT_USAGE);
            }
        };
        let port = match args.iter().position(|a| a == "--port") {
            Some(i) => match args.get(i + 1).and_then(|v| v.parse::<u16>().ok()) {
                Some(port) => port,
                None => {
                    eprintln!("durero: --port requiere un puerto entre 0 y 65535");
                    std::process::exit(EXIT_USAGE);
                }
            },
            None => 4173,
        };
        let interval = match args.iter().position(|a| a == "--interval") {
            Some(i) => match args
                .get(i + 1)
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| (50..=60_000).contains(v))
            {
                Some(ms) => ms,
                None => {
                    eprintln!("durero: --interval requiere un valor entre 50 y 60000 ms");
                    std::process::exit(EXIT_USAGE);
                }
            },
            None => 250,
        };
        let out_dir = args
            .iter()
            .position(|a| a == "--out")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("durero-serve-{}", std::process::id()))
            });
        let code = serve::serve(Path::new(&path), out_dir.clone(), port, interval, || {
            run(
                &path,
                true,
                true,
                false,
                false,
                false,
                false,
                trace_values,
                false,
                false,
                false,
                Some(out_dir.clone()),
                None,
                template_file.clone(),
                false,
                theme,
                theme_explicit,
                page_size,
                margin,
                OutputFormat::Human,
            )
        });
        if let Err(error) = code {
            eprintln!("durero: {error}");
            std::process::exit(EXIT_IO);
        }
        std::process::exit(0);
    }
    // HER-05: `durero watch <doc.dur> [--out dir] [--interval ms] [--times N]`
    if args[0] == "watch" {
        let path = match args.get(1) {
            Some(p) if !p.starts_with("--") => p.clone(),
            _ => {
                eprintln!(
                    "uso: durero watch <archivo.dur> [--out <dir>] [--interval <ms>] [--times <n>]"
                );
                std::process::exit(EXIT_USAGE);
            }
        };
        if !Path::new(&path).is_file() {
            eprintln!("durero: no se pudo leer {}: no existe", path);
            std::process::exit(EXIT_IO);
        }
        let interval = match args.iter().position(|a| a == "--interval") {
            Some(i) => match args.get(i + 1).and_then(|v| v.parse::<u64>().ok()) {
                Some(ms) if (50..=60_000).contains(&ms) => ms,
                _ => {
                    eprintln!("durero: --interval requiere un valor entre 50 y 60000 ms");
                    std::process::exit(EXIT_USAGE);
                }
            },
            None => 250,
        };
        let times = match args.iter().position(|a| a == "--times") {
            Some(i) => match args.get(i + 1).and_then(|v| v.parse::<usize>().ok()) {
                Some(n) if n > 0 => Some(n),
                _ => {
                    eprintln!("durero: --times requiere un entero mayor que cero");
                    std::process::exit(EXIT_USAGE);
                }
            },
            None => None,
        };
        let out_dir = args
            .iter()
            .position(|a| a == "--out")
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from);
        println!("[watch] vigilando {} (cada {} ms)", path, interval);
        watch::watch(Path::new(&path), interval, times, || {
            run(
                &path,
                false,
                false,
                false,
                false,
                false,
                false,
                trace_values,
                false,
                false,
                false,
                out_dir.clone(),
                None,
                template_file.clone(),
                false,
                theme,
                theme_explicit,
                page_size,
                margin,
                OutputFormat::Human,
            )
        });
        std::process::exit(0);
    }
    // HER-04: `durero fmt <doc.dur> [--check] [--out archivo]` — formateador.
    if args[0] == "fmt" {
        let path = match args.get(1) {
            Some(p) if !p.starts_with("--") => p.clone(),
            _ => {
                eprintln!("uso: durero fmt <archivo.dur> [--check]");
                std::process::exit(EXIT_USAGE);
            }
        };
        let src = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("durero: no se pudo leer {}: {}", path, e);
                std::process::exit(EXIT_IO);
            }
        };
        let (formatted, n) = fmt::format(&src);
        if args.iter().any(|a| a == "--check") {
            if n == 0 {
                println!("[ok] {}", path);
                std::process::exit(EXIT_OK);
            }
            eprintln!(
                "aviso[W0200]: {} no está formateado ({} línea(s) cambiarían)",
                path, n
            );
            std::process::exit(EXIT_DOCUMENT);
        }
        if let Err(e) = std::fs::write(&path, &formatted) {
            eprintln!("durero: no se pudo escribir {}: {}", path, e);
            std::process::exit(EXIT_IO);
        }
        println!(
            "{} formateado {} ({} línea(s))",
            paint(use_color(&args), "32", "[ok]"),
            path,
            n
        );
        std::process::exit(EXIT_OK);
    }
    let color = use_color(&args);
    let path = args[0].clone();
    let only_html = args.iter().any(|a| a == "--html");
    let no_pdf = args.iter().any(|a| a == "--no-pdf");
    let check = args.iter().any(|a| a == "--check");
    let timings = args.iter().any(|a| a == "--timings");
    let stats = args.iter().any(|a| a == "--stats");
    let typor = args.iter().any(|a| a == "--typography-report");
    let embed = args.iter().any(|a| a == "--embed");
    let out_dir = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    // OUT-06: --epub emite además (o solo) el libro en EPUB 3
    let only_epub = args.iter().any(|a| a == "--epub");
    // TIP-34: --ttf <fuente.ttf> incrusta un subconjunto de la fuente en el PDF
    let ttf_path = args
        .iter()
        .position(|a| a == "--ttf")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    if args.iter().any(|a| a == "--ttf") && ttf_path.is_none() {
        eprintln!("durero: --ttf necesita la ruta de una fuente .ttf");
        std::process::exit(EXIT_USAGE);
    }
    if only_epub && template_file.is_some() {
        eprintln!("durero: --template-file solo aplica a PDF y HTML; no se combina con --epub");
        std::process::exit(EXIT_USAGE);
    }

    std::process::exit(run(
        &path,
        only_html,
        no_pdf,
        check,
        timings,
        stats,
        typor,
        trace_values,
        verification_report,
        embed,
        color,
        out_dir,
        ttf_path,
        template_file,
        only_epub,
        theme,
        theme_explicit,
        page_size,
        margin,
        output_format,
    ));
}

/// HER-23: color en la salida si es terminal, sin `--no-color` ni `NO_COLOR`.
fn use_color(args: &[String]) -> bool {
    use std::io::IsTerminal;
    if args.iter().any(|a| a == "--no-color") {
        return false;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    std::io::stdout().is_terminal()
}

fn paint(color: bool, code: &str, text: &str) -> String {
    if color {
        format!("\x1b[{}m{}\x1b[0m", code, text)
    } else {
        text.to_string()
    }
}

fn pdfinfo_path(args: &[String]) -> Option<&str> {
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => i += 2,
            "--tounicode" => i += 1,
            value if value.starts_with('-') => i += 1,
            value => return Some(value),
        }
    }
    None
}

/// HER-10: `durero pdfinfo archivo.pdf` — páginas, fuentes, imágenes, tamaño.
fn cmd_pdfinfo(path: Option<&str>, tounicode: bool, format: OutputFormat) -> i32 {
    let path = match path {
        Some(p) => p,
        None => {
            eprintln!("uso: durero pdfinfo <archivo.pdf>");
            return EXIT_USAGE;
        }
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("durero: no se pudo leer {}: {}", path, e);
            return EXIT_IO;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let pages = text.matches("/Type /Page ").count();
    let mut fonts: Vec<String> = Vec::new();
    for seg in text.split("/BaseFont /").skip(1) {
        let name: String = seg
            .chars()
            .take_while(|c| !c.is_whitespace() && *c != '/')
            .collect();
        if !name.is_empty() && !fonts.contains(&name) {
            fonts.push(name);
        }
    }
    let images = text.matches("/Subtype /Image").count();
    let header: String = bytes
        .iter()
        .take_while(|b| **b != b'\n')
        .map(|b| *b as char)
        .collect();
    if !header.starts_with("%PDF-") {
        eprintln!("durero: {} no tiene una cabecera PDF válida", path);
        return EXIT_DOCUMENT;
    }

    // REN-07: cuánto pesan los contenidos de página comprimidos (Flate) frente
    // a lo que pesarían en claro. Se descomprime con el zlib propio.
    let (mut packed, mut plain, mut n_flate) = (0usize, 0usize, 0usize);
    let mut i = 0usize;
    while let Some(p) = find_bytes(&bytes, b"/Filter /FlateDecode /Length ", i) {
        let st = match find_bytes(&bytes, b"stream\n", p) {
            Some(x) => x + 7,
            None => break,
        };
        let en = match find_bytes(&bytes, b"\nendstream", st) {
            Some(x) => x,
            None => break,
        };
        if let Ok(raw) = durero_pdf::zlib::decompress(&bytes[st..en]) {
            packed += en - st;
            plain += raw.len();
            n_flate += 1;
        }
        i = en + 1;
    }

    let mut maps: Vec<(String, Vec<(u32, u32)>)> = Vec::new();
    if tounicode {
        let mut j = 0usize;
        while let Some(p) = find_bytes(&bytes, b"/Type /CMap /CMapName /", j) {
            let name: String = String::from_utf8_lossy(&bytes[p + 23..])
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '/')
                .collect();
            let st = match find_bytes(&bytes, b"stream\n", p) {
                Some(x) => x + 7,
                None => break,
            };
            let en = match find_bytes(&bytes, b"\nendstream", st) {
                Some(x) => x,
                None => break,
            };
            if let Ok(raw) = durero_pdf::zlib::decompress(&bytes[st..en]) {
                let text = String::from_utf8_lossy(&raw);
                maps.push((name, durero_pdf::tounicode::parse_bfchar(&text)));
            }
            j = en + 1;
        }
    }

    if format == OutputFormat::Json {
        let fonts_json = fonts
            .iter()
            .map(|font| json_string(font))
            .collect::<Vec<_>>()
            .join(",");
        let maps_json = maps
            .iter()
            .map(|(name, pairs)| {
                let pairs_json = pairs
                    .iter()
                    .map(|(byte, codepoint)| {
                        format!("{{\"byte\":{},\"codepoint\":{}}}", byte, codepoint)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"name\":{},\"pairs\":[{}]}}",
                    json_string(name),
                    pairs_json
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let mut fields = vec![
            "\"schema_version\":1".to_string(),
            "\"command\":\"pdfinfo\"".to_string(),
            format!("\"file\":{}", json_string(path)),
            format!(
                "\"pdf_version\":{}",
                json_string(header.trim().strip_prefix("%PDF-").unwrap_or(header.trim()))
            ),
            format!("\"bytes\":{}", bytes.len()),
            format!("\"pages\":{}", pages),
            format!("\"fonts\":[{}]", fonts_json),
            format!("\"images\":{}", images),
            format!(
                "\"content_streams\":{{\"count\":{},\"packed_bytes\":{},\"uncompressed_bytes\":{}}}",
                n_flate, packed, plain
            ),
        ];
        if tounicode {
            fields.push(format!("\"tounicode_maps\":[{}]", maps_json));
        }
        println!("{{{}}}", fields.join(","));
        return EXIT_OK;
    }

    println!("archivo: {}", path);
    println!("versión: {} ({} bytes)", header.trim(), bytes.len());
    println!("páginas: {}", pages);
    println!("fuentes: {} ({})", fonts.len(), fonts.join(", "));
    println!("imágenes: {}", images);
    if n_flate > 0 && plain > 0 {
        let pct = (packed as f64 - plain as f64) / plain as f64 * 100.0;
        println!(
            "contenido: {} stream(s) Flate, {} B → {} B ({:+.1} %)",
            n_flate, plain, packed, pct
        );
    }
    if tounicode {
        if maps.is_empty() {
            println!("tounicode: (ninguno)");
        } else {
            for (name, pairs) in &maps {
                let sample: Vec<String> = pairs
                    .iter()
                    .filter(|(b, _)| [0x97u32, 0x96, 0xAB, 0xBB, 0x80].contains(b))
                    .map(|(b, cp)| format!("{:02X}→U+{:04X}", b, cp))
                    .collect();
                println!(
                    "tounicode: {} ({} pares) {}",
                    name,
                    pairs.len(),
                    sample.join(" ")
                );
            }
        }
    }
    EXIT_OK
}

fn find_bytes(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if from >= hay.len() || needle.is_empty() {
        return None;
    }
    hay[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

/// VER-13: añade al documento PDF-only las cotas declaradas que Ábada verificó.
fn pdf_document_with_range_note(
    document: &doc::Document,
    ranges: &[synth::DeclaredRange],
) -> doc::Document {
    let mut pdf_document = document.clone();
    if ranges.is_empty() {
        return pdf_document;
    }

    let mut paragraphs = vec![vec![doc::Inline::Text(
        "Intervalos declarados con where en los tipos de calc y aceptados por Ábada; son cotas del tipo, no valores concretos calculados.".into(),
    )]];
    paragraphs.extend(ranges.iter().map(|range| {
        vec![doc::Inline::Text(format!(
            "{} — {} — intervalo declarado: {} .. {} (línea {})",
            range.type_name, range.type_expr, range.lower, range.upper, range.dur_line
        ))]
    }));
    pdf_document.blocks.push(doc::Block::Note(doc::NoteBlock {
        title: Some(vec![doc::Inline::Text(
            "Nota técnica — intervalos declarados".into(),
        )]),
        paragraphs,
        span: doc::Span { line: 0, col: 1 },
    }));
    pdf_document
}

#[derive(Clone, Copy)]
struct Stats {
    words: usize,
    paragraphs: usize,
    headings: usize,
    figures: usize,
    tables: usize,
    equations: usize,
    lists: usize,
    pages: usize,
    interpolations: usize,
    contracts: usize,
}

/// HER-08: cuentas de un documento (se llama al final del pipeline con lo ya verificado).
fn collect_stats(
    parsed: &doc::Document,
    syn: &synth::Synthesis,
    pdf_bytes: Option<&[u8]>,
) -> Stats {
    let mut words = 0usize;
    let mut paragraphs = 0usize;
    let mut headings = 0usize;
    let mut figures = 0usize;
    let mut tables = 0usize;
    let mut equations = 0usize;
    let mut lists = 0usize;
    for block in &parsed.blocks {
        match block {
            doc::Block::Paragraph(p) => {
                paragraphs += 1;
                words += doc::plain_text_in(&p.content, &BTreeMap::new(), &BTreeMap::new())
                    .split_whitespace()
                    .count();
            }
            doc::Block::Heading(h) => {
                headings += 1;
                words += doc::plain_text_in(&h.content, &BTreeMap::new(), &BTreeMap::new())
                    .split_whitespace()
                    .count();
            }
            doc::Block::Figure(_) => figures += 1,
            doc::Block::Table(_) => tables += 1,
            doc::Block::Math(_) => equations += 1,
            doc::Block::List(list) => {
                lists += 1;
                for item in &list.items {
                    words += doc::plain_text_in(item, &BTreeMap::new(), &BTreeMap::new())
                        .split_whitespace()
                        .count();
                }
            }
            _ => {}
        }
    }
    let pages = pdf_bytes
        .map(|bytes| {
            String::from_utf8_lossy(bytes)
                .matches("/Type /Page ")
                .count()
        })
        .unwrap_or(0);
    Stats {
        words,
        paragraphs,
        headings,
        figures,
        tables,
        equations,
        lists,
        pages,
        interpolations: syn.interps.len(),
        contracts: syn.contracts.len() + syn.type_contracts.len(),
    }
}

fn stats_json(stats: Stats) -> String {
    format!(
        "{{\"words\":{},\"paragraphs\":{},\"headings\":{},\"figures\":{},\"tables\":{},\"equations\":{},\"lists\":{},\"pages\":{},\"interpolations\":{},\"contracts\":{}}}",
        stats.words, stats.paragraphs, stats.headings, stats.figures, stats.tables,
        stats.equations, stats.lists, stats.pages, stats.interpolations, stats.contracts
    )
}

fn print_stats(path: &str, stats: Stats) {
    println!(
        "[stats] {}: {} palabras, {} párrafos, {} encabezados, {} figuras, {} tablas, {} ecuaciones, {} listas, {} páginas, {} interpolación(es), {} contrato(s)",
        path, stats.words, stats.paragraphs, stats.headings, stats.figures, stats.tables,
        stats.equations, stats.lists, stats.pages, stats.interpolations, stats.contracts
    );
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn trace_oracle_human(
    values: &BTreeMap<String, String>,
    contracts: &[verify::ContractResult],
    type_contracts: &[verify::TypeContractResult],
) {
    eprintln!("[trace-valores] valores expuestos por el oráculo de Ábada:");
    if values.is_empty() {
        eprintln!("  (ninguno)");
    }
    for (name, value) in values {
        eprintln!("  {name} = {value}");
    }
    for contract in contracts {
        let name = contract
            .name
            .as_deref()
            .map(|name| format!("«{name}»"))
            .unwrap_or_else(|| contract.n.to_string());
        eprintln!(
            "  contrato {name} (línea {}): {}",
            contract.dur_line,
            if contract.ok { "verdadero" } else { "FALSO" }
        );
    }
    for contract in type_contracts {
        eprintln!(
            "  assert tipo {}: {} -> {} ({})",
            contract.target,
            contract.expected_type,
            contract.actual_shape,
            if contract.ok {
                "coincide"
            } else {
                "no coincide"
            }
        );
    }
}

fn verification_report_lines(verified: &verify::Verified) -> Vec<String> {
    let mut lines = vec!["Resultado: todas las comprobaciones pasaron.".to_string()];
    if verified.contract_results.is_empty()
        && verified.type_contract_results.is_empty()
        && verified.table_total_results.is_empty()
    {
        lines.push("No había contratos ni totales de tabla declarados.".into());
        return lines;
    }

    for contract in &verified.contract_results {
        let name = contract
            .name
            .as_deref()
            .map(|name| format!("«{name}»"))
            .unwrap_or_else(|| format!("contrato {}", contract.n));
        lines.push(format!(
            "Contrato {name} (línea {}): {} — correcto.",
            contract.dur_line, contract.expr
        ));
    }
    for contract in &verified.type_contract_results {
        lines.push(format!(
            "Contrato de tipo {} (línea {}): {} tiene forma {}; se esperaba {} — correcto.",
            contract.n,
            contract.dur_line,
            contract.target,
            contract.actual_shape,
            contract.expected_type
        ));
    }
    for total in &verified.table_total_results {
        lines.push(format!(
            "{}: suma de {} {} — {} = {}.",
            total.table, total.direction, total.index, total.calculated, total.declared
        ));
    }
    lines
}

fn emit_report_json(
    command: &str,
    path: &str,
    stats: Option<Stats>,
    timings_ms: &[(String, f64)],
    verified: &verify::Verified,
    syn: &synth::Synthesis,
    trace_values: bool,
) {
    let values_json = syn
        .interps
        .iter()
        .filter_map(|interp| {
            let value = verified.values.get(&interp.name)?;
            Some(format!(
                "{{\"name\":{},\"value\":{},\"span\":{{\"line\":{}}}}}",
                json_string(&interp.name),
                json_string(value),
                interp.dur_line
            ))
        })
        .collect::<Vec<_>>()
        .join(",");
    let mut contract_entries = Vec::new();
    for contract in &verified.contract_results {
        let order = contract_entries.len();
        contract_entries.push((
            contract.dur_line,
            order,
            format!(
                "{{\"kind\":\"expression\",\"number\":{},\"name\":{},\"expression\":{},\"ok\":{},\"span\":{{\"line\":{},\"column\":{}}}}}",
                contract.n,
                contract.name.as_deref().map(json_string).unwrap_or_else(|| "null".into()),
                json_string(&contract.expr),
                contract.ok,
                contract.dur_line,
                contract.dur_col
            ),
        ));
    }
    for contract in &verified.type_contract_results {
        let order = contract_entries.len();
        contract_entries.push((
            contract.dur_line,
            order,
            format!(
                "{{\"kind\":\"type_shape\",\"number\":{},\"target\":{},\"expected_type\":{},\"actual_shape\":{},\"ok\":{},\"span\":{{\"line\":{},\"column\":{}}}}}",
                contract.n,
                json_string(&contract.target),
                json_string(&contract.expected_type),
                json_string(&contract.actual_shape),
                contract.ok,
                contract.dur_line,
                contract.dur_col
            ),
        ));
    }
    contract_entries.sort_by_key(|(line, order, _)| (*line, *order));
    let contracts_json = contract_entries
        .into_iter()
        .map(|(_, _, json)| json)
        .collect::<Vec<_>>()
        .join(",");

    let mut fields = vec![
        "\"schema_version\":1".to_string(),
        format!("\"command\":{}", json_string(command)),
        format!("\"document\":{}", json_string(path)),
        format!("\"values\":[{}]", values_json),
        format!("\"contracts\":[{}]", contracts_json),
    ];
    if trace_values {
        let oracle_values = verified
            .values
            .iter()
            .map(|(name, value)| {
                format!(
                    "{{\"name\":{},\"value\":{}}}",
                    json_string(name),
                    json_string(value)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        fields.push(format!("\"oracle_values\":[{}]", oracle_values));
    }
    if let Some(stats) = stats {
        fields.push(format!("\"stats\":{}", stats_json(stats)));
    }
    if !timings_ms.is_empty() {
        let timings = timings_ms
            .iter()
            .map(|(name, value)| format!("{}:{:.3}", json_string(name), value))
            .collect::<Vec<_>>()
            .join(",");
        fields.push(format!("\"timings_ms\":{{{}}}", timings));
    }
    println!("{{{}}}", fields.join(","));
}

fn unicode_error_line(source: &str, error: &str) -> Option<usize> {
    let start = error.find("U+")?;
    let digits: String = error[start + 2..]
        .chars()
        .take_while(|ch| ch.is_ascii_hexdigit())
        .collect();
    let codepoint = u32::from_str_radix(&digits, 16).ok()?;
    let character = char::from_u32(codepoint)?;
    source
        .lines()
        .position(|line| line.contains(character))
        .map(|line| line + 1)
}

fn report_time(
    format: OutputFormat,
    name: &str,
    elapsed_ms: f64,
    timings: &mut Vec<(String, f64)>,
) {
    if format == OutputFormat::Json {
        timings.push((name.to_string(), elapsed_ms));
    } else {
        println!("[time] {} {:.2} ms", name, elapsed_ms);
    }
}

#[allow(clippy::too_many_arguments)]
fn run(
    path: &str,
    only_html: bool,
    no_pdf: bool,
    check: bool,
    timings: bool,
    stats: bool,
    typor: bool,
    trace_values: bool,
    verification_report: bool,
    embed: bool,
    color: bool,
    out_dir: Option<PathBuf>,
    ttf_path: Option<PathBuf>,
    template_file: Option<PathBuf>,
    only_epub: bool,
    theme: &str,
    theme_explicit: bool,
    page_size: Option<&str>,
    margin: Option<f64>,
    format: OutputFormat,
) -> i32 {
    use std::time::Instant;
    let t_all = Instant::now();
    if verification_report && (only_html || no_pdf || check || only_epub) {
        eprintln!("durero: --informe-verificacion requiere una compilación que emita PDF; no se combina con --check, --html, --no-pdf o --epub");
        return EXIT_USAGE;
    }
    let mut timing_values: Vec<(String, f64)> = Vec::new();
    let mut resolved_assets = None;
    let mut style_overrides = None;
    if let Some(template_path) = &template_file {
        let file = match std::fs::File::open(template_path) {
            Ok(file) => file,
            Err(error) => {
                eprintln!(
                    "durero: no se pudo leer plantilla {}: {}",
                    template_path.display(),
                    error
                );
                return EXIT_IO;
            }
        };
        let declared_size = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(error) => {
                eprintln!(
                    "durero: no se pudo inspeccionar plantilla {}: {}",
                    template_path.display(),
                    error
                );
                return EXIT_IO;
            }
        };
        if declared_size > template::MAX_TEMPLATE_BYTES as u64 {
            eprintln!(
                "error[PLA-24]: {}:1: plantilla excede el límite de {} bytes",
                template_path.display(),
                template::MAX_TEMPLATE_BYTES
            );
            return EXIT_DOCUMENT;
        }
        let mut bytes = Vec::with_capacity(declared_size as usize);
        let mut bounded = file.take(template::MAX_TEMPLATE_BYTES as u64 + 1);
        if let Err(error) = bounded.read_to_end(&mut bytes) {
            eprintln!(
                "durero: no se pudo leer plantilla {}: {}",
                template_path.display(),
                error
            );
            return EXIT_IO;
        }
        if bytes.len() > template::MAX_TEMPLATE_BYTES {
            eprintln!(
                "error[PLA-24]: {}:1: plantilla excede el límite de {} bytes",
                template_path.display(),
                template::MAX_TEMPLATE_BYTES
            );
            return EXIT_DOCUMENT;
        }
        let parsed_template =
            match template::parse_bytes(template_path.display().to_string(), &bytes) {
                Ok(parsed) => parsed,
                Err(diagnostics) => {
                    for diagnostic in diagnostics {
                        eprintln!("error[PLA-24]: {diagnostic}");
                    }
                    return EXIT_DOCUMENT;
                }
            };
        let template_model = match parsed_template.validate() {
            Ok(model) => model,
            Err(diagnostics) => {
                for diagnostic in diagnostics {
                    eprintln!("error[PLA-24]: {diagnostic}");
                }
                return EXIT_DOCUMENT;
            }
        };
        style_overrides = Some(template_model.style_overrides());
        resolved_assets = Some(
            match template_assets::resolve(template_path, &template_model) {
                Ok(assets) => {
                    debug_assert!(assets.all_paths_are_canonical());
                    debug_assert!(assets.total_bytes() <= template_assets::MAX_TOTAL_ASSET_BYTES);
                    debug_assert!(["font.body", "font.heading", "font.caption", "font.mono"]
                        .iter()
                        .all(|key| {
                            let declared = template_model.get(key).is_some()
                                || template_model.get(&format!("{key}.file")).is_some();
                            assets.get(key).is_some() == declared
                        }));
                    assets
                }
                Err(diagnostics) => {
                    for diagnostic in diagnostics {
                        eprintln!("error[PLA-24]: {diagnostic}");
                    }
                    return EXIT_DOCUMENT;
                }
            },
        );
    }
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("durero: no se pudo leer {}: {}", path, e);
            return EXIT_IO;
        }
    };
    let t_parse = Instant::now();
    let parsed = match doc::parse(&src) {
        Ok(d) => d,
        Err(e) => {
            eprintln!(
                "error[D0900]: error de sintaxis del documento\n  --> {}:{}:{}\n   |\n   | {}\n",
                path, e.span.line, e.span.col, e.msg
            );
            return EXIT_DOCUMENT;
        }
    };

    let mut parsed = parsed;
    if let Some(base_profile) = style_overrides
        .as_ref()
        .and_then(|style| style.base_profile.as_deref())
    {
        if let Some(profile) = doc::Template::from_name(base_profile) {
            // La base declarada por `.durt` prevalece sobre `template` del `.dur`.
            parsed.template = profile;
        }
    }
    if let Some(style) = style_overrides.as_ref() {
        let explicit_size = match page_size {
            Some("A4") => Some((595.28, 841.89)),
            Some("A5") => Some((419.53, 595.28)),
            Some("B5") => Some((499.84, 708.66)),
            _ => None,
        };
        if let Err(message) =
            durero_pdf::validate_style_layout(parsed.template, explicit_size, margin, style)
        {
            let file = template_file
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "<plantilla>".into());
            eprintln!("error[PLA-24]: {file}:1: {message}");
            return EXIT_DOCUMENT;
        }
    }
    // VER-20: etiquetas duplicadas
    if let Some(e) = doc::duplicate_labels(&parsed) {
        eprintln!(
            "error[D0900]: error de sintaxis del documento\n  --> {}:{}:{}\n   |\n   | {}\n",
            path, e.span.line, e.span.col, e.msg
        );
        return EXIT_DOCUMENT;
    }
    // LEN-15: avisos de probable errata en palabras clave (no bloquean)
    for (line, word, sug) in doc::keyword_warnings(&src) {
        eprintln!(
            "aviso[W0100]: {}:{}: «{}» parece un error de palabra clave — ¿quisiste decir `{}`?",
            path, line, word, sug
        );
    }
    if let Some(e) = doc::check_citations(&parsed) {
        // BIB-09: cita sin referencia — código propio D0901 (SPEC §9)
        eprintln!(
            "error[D0901]: cita sin referencia bibliográfica\n  --> {}:{}:{}\n   |\n   | {}\n",
            path, e.span.line, e.span.col, e.msg
        );
        return EXIT_DOCUMENT;
    }
    let numbering = doc::number_document(&mut parsed);
    if let Some(e) = doc::check_refs(&parsed, &numbering) {
        eprintln!(
            "error[D0900]: error de sintaxis del documento\n  --> {}:{}:{}\n   |\n   | {}\n",
            path, e.span.line, e.span.col, e.msg
        );
        return EXIT_DOCUMENT;
    }

    if timings {
        report_time(
            format,
            "parse",
            t_parse.elapsed().as_secs_f64() * 1000.0,
            &mut timing_values,
        );
    }
    // VER-21: aviso si una figura declara `source` y el archivo no está
    let base_dir = Path::new(path).parent().map(|p| p.to_path_buf());
    for b in &parsed.blocks {
        if let doc::Block::Figure(f) = b {
            if let Some(src_fig) = &f.source {
                let p2 = match &base_dir {
                    Some(d) if !d.as_os_str().is_empty() => d.join(src_fig),
                    _ => PathBuf::from(src_fig),
                };
                if !p2.exists() {
                    eprintln!(
                        "aviso[W0101]: {}:{}: la figura apunta a `{}` y el archivo no existe — se compondrá solo el rótulo",
                        path, f.span.line, src_fig
                    );
                }
            }
        }
    }

    let t_synth = Instant::now();
    let syn = synth::synthesize(&parsed);
    // directorio de trabajo por proceso: dos `durero` en paralelo (p. ej. los
    // tests) no deben pisarse el módulo sintetizado.
    let work_dir = std::env::temp_dir().join(format!("durero-work-{}", std::process::id()));

    if timings {
        report_time(
            format,
            "synth",
            t_synth.elapsed().as_secs_f64() * 1000.0,
            &mut timing_values,
        );
    }
    let t_verify = Instant::now();
    let verified = match verify::verify(&parsed, &syn, path, &work_dir) {
        verify::VerifyOutcome::Ok(v) => v,
        verify::VerifyOutcome::Rejected {
            diags,
            dur_lines,
            raw: _,
        } => {
            eprintln!("error[D0101]: el documento no verifica — Ábada rechazó el módulo\n");
            for (d, dl) in diags.iter().zip(dur_lines.iter()) {
                let mut out = d.render();
                // el render de Ábada habla del módulo sintetizado; se ancla al .dur
                if *dl > 0 {
                    out = out.replace(
                        &format!("--> {}", syn.module),
                        &format!("--> {} (línea del .dur)", path),
                    );
                    // reescribir la línea del span en el encabezado `--> contexto:l:c`
                    out = relabel_span_line(&out, *dl);
                }
                eprintln!("{}", out.trim_end());
                let (source_path, source_line) = if *dl > 0 {
                    (path, *dl)
                } else {
                    (d.context.as_str(), d.line.unwrap_or(0))
                };
                if source_line > 0 {
                    if let Some(snippet) = source_excerpt(source_path, source_line, d.col) {
                        eprintln!("{}", snippet);
                    }
                }
                eprintln!();
            }
            eprintln!("El documento NO se emite.");
            return EXIT_DOCUMENT;
        }
        verify::VerifyOutcome::ContractViolated { results, values } => {
            if trace_values {
                trace_oracle_human(&values, &results, &[]);
            }
            eprintln!("error[D0210]: contrato editorial violado — el documento NO se emite\n");
            for r in results.iter().filter(|r| !r.ok) {
                let label = match &r.name {
                    Some(n) => format!("«{n}»"),
                    None => format!("{}", r.n),
                };
                eprintln!(
                    "  · contrato {} ({}:{}): {}  →  FALSA",
                    label, path, r.dur_line, r.expr
                );
            }
            eprintln!("\nCorrige el valor, el cálculo o la aserción. El PDF no se genera.");
            return EXIT_DOCUMENT;
        }
        verify::VerifyOutcome::TypeContractViolated { results } => {
            if trace_values {
                eprintln!("[trace-valores] no se ejecutaron valores: falló la forma de tipo antes del oráculo.");
            }
            eprintln!(
                "error[D0211]: contrato de tipo de forma violado — el documento NO se emite\n"
            );
            for result in results.iter().filter(|result| !result.ok) {
                eprintln!(
                    "  · assert tipo ({}:{}): {} : {}  →  forma recibida {}",
                    path, result.dur_line, result.target, result.expected_type, result.actual_shape
                );
                if let Some(snippet) = source_excerpt(path, result.dur_line, None) {
                    eprintln!("{}", snippet);
                }
            }
            eprintln!("\nAjusta el tipo declarado o la forma exigida.");
            return EXIT_DOCUMENT;
        }
        verify::VerifyOutcome::EvalError {
            code,
            msg,
            dur_line,
        } => {
            match dur_line {
                Some(l) => eprintln!("error[{}]: {}\n  --> {}:{}", code, msg, path, l),
                None => eprintln!("error[{}]: {}", code, msg),
            }
            if matches!(code, "D0122" | "D0212") {
                eprintln!("El documento NO se emite.");
            }
            return EXIT_DOCUMENT;
        }
    };

    if trace_values && format == OutputFormat::Human {
        trace_oracle_human(
            &verified.values,
            &verified.contract_results,
            &verified.type_contract_results,
        );
    }

    if timings {
        report_time(
            format,
            "verify",
            t_verify.elapsed().as_secs_f64() * 1000.0,
            &mut timing_values,
        );
    }
    let ok_tag = paint(color, "32", "[ok]");
    if format == OutputFormat::Human {
        println!(
            "{} verificado por Ábada ({} funciones en el módulo sintetizado)",
            ok_tag,
            syn.source.matches("function ").count()
        );
    }
    for r in &verified.contract_results {
        if format == OutputFormat::Json {
            continue;
        }
        let label = match &r.name {
            Some(n) => format!("«{n}»"),
            None => format!("{}", r.n),
        };
        println!(
            "{} contrato {} cumple ({}:{}): {}",
            ok_tag, label, path, r.dur_line, r.expr
        );
    }

    // render
    let dir = out_dir.unwrap_or_else(|| {
        Path::new(path)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    });
    let stem = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("documento");

    if typor {
        // TIP-16: inspector tipográfico — no toca el PDF, solo informa
        let rep = durero_pdf::typography_report(&parsed, &verified.values, &numbering);
        println!(
            "[typography] {}: {} páginas, {} líneas de cuerpo, {} guionadas, {} viudas, {} justificadas tensas",
            path, rep.pages, rep.lines, rep.hyphenated, rep.runts, rep.tight_justified
        );
    }

    if check {
        // OUT-12: `--check` — verifica y no emite artefactos
        let stats_value = if stats {
            Some(collect_stats(&parsed, &syn, None))
        } else {
            None
        };
        if format == OutputFormat::Human {
            if let Some(stats_value) = stats_value {
                print_stats(path, stats_value);
            }
            println!(
                "[ok] comprobado: {} — sin emitir artefactos (--check)",
                path
            );
        }
        if timings {
            report_time(
                format,
                "total",
                t_all.elapsed().as_secs_f64() * 1000.0,
                &mut timing_values,
            );
        }
        if format == OutputFormat::Json {
            emit_report_json(
                "check",
                path,
                stats_value,
                &timing_values,
                &verified,
                &syn,
                trace_values,
            );
        }
        return EXIT_OK;
    }

    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!(
            "durero: no se pudo crear el directorio {}: {}",
            dir.display(),
            e
        );
        return EXIT_IO;
    }

    let html_base = Path::new(path).parent().map(|p| p.to_path_buf());
    if only_epub {
        let t_epub = Instant::now();
        let (name, bytes) = epub::build(
            &parsed,
            &verified.values,
            &syn,
            &numbering,
            html_base.as_deref(),
        );
        let ep = dir.join(&name);
        if let Err(e) = std::fs::write(&ep, &bytes) {
            eprintln!("durero: no se pudo escribir {}: {}", ep.display(), e);
            return EXIT_IO;
        }
        if format == OutputFormat::Human {
            println!(
                "{} EPUB emitido: {} ({} bytes)",
                ok_tag,
                ep.display(),
                bytes.len()
            );
        }
        if timings {
            report_time(
                format,
                "epub",
                t_epub.elapsed().as_secs_f64() * 1000.0,
                &mut timing_values,
            );
        }
        if format == OutputFormat::Json {
            let stats_value = if stats {
                Some(collect_stats(&parsed, &syn, None))
            } else {
                None
            };
            if timings {
                report_time(
                    format,
                    "total",
                    t_all.elapsed().as_secs_f64() * 1000.0,
                    &mut timing_values,
                );
            }
            emit_report_json(
                "compile",
                path,
                stats_value,
                &timing_values,
                &verified,
                &syn,
                trace_values,
            );
        }
        return EXIT_OK;
    }
    let t_html = Instant::now();
    let html = html::render_html(
        &parsed,
        &verified.values,
        &syn,
        &numbering,
        embed,
        html_base.as_deref(),
        theme,
        theme_explicit,
        page_size,
        margin,
        style_overrides.as_ref(),
    );
    let html_name = format!("{}.html", stem);
    let html_path = dir.join(&html_name);
    if timings {
        report_time(
            format,
            "html",
            t_html.elapsed().as_secs_f64() * 1000.0,
            &mut timing_values,
        );
    }

    let mut pdf_for_stats: Option<Vec<u8>> = None;
    let mut pdf_name: Option<String> = None;
    if !only_html && !no_pdf {
        let t_pdf = Instant::now();
        let base_dir = Path::new(path).parent().map(|p| p.to_path_buf());
        let size_pt = match page_size {
            Some("A4") => Some((595.28, 841.89)),
            Some("A5") => Some((419.53, 595.28)),
            Some("B5") => Some((499.84, 708.66)),
            _ => None,
        };
        let mut pdf_style = style_overrides.clone().unwrap_or_default();
        if theme_explicit {
            pdf_style.palette = template::PaletteOverrides::default();
        }
        let assets = resolved_assets.as_ref();
        let fallbacks = |role: &str, count: usize| {
            (1..=count)
                .filter_map(|index| {
                    assets
                        .and_then(|assets| assets.get(&format!("font.{role}.fallback.{index}")))
                        .map(|asset| asset.bytes.as_slice())
                })
                .collect::<Vec<_>>()
        };
        let body_fallbacks = fallbacks("body", pdf_style.fonts.body_fallbacks.len());
        let heading_fallbacks = fallbacks("heading", pdf_style.fonts.heading_fallbacks.len());
        let caption_fallbacks = fallbacks("caption", pdf_style.fonts.caption_fallbacks.len());
        let mono_fallbacks = fallbacks("mono", pdf_style.fonts.mono_fallbacks.len());
        let local_fonts = assets
            .map(|assets| durero_pdf::LocalFontBytes {
                body: assets.get("font.body").map(|asset| asset.bytes.as_slice()),
                body_fallbacks: &body_fallbacks,
                heading: assets
                    .get("font.heading")
                    .map(|asset| asset.bytes.as_slice()),
                heading_fallbacks: &heading_fallbacks,
                caption: assets
                    .get("font.caption")
                    .map(|asset| asset.bytes.as_slice()),
                caption_fallbacks: &caption_fallbacks,
                mono: assets.get("font.mono").map(|asset| asset.bytes.as_slice()),
                mono_fallbacks: &mono_fallbacks,
            })
            .unwrap_or_default();
        let pdf_doc = pdf_document_with_range_note(&parsed, &syn.declared_ranges);
        let verification_report_lines =
            verification_report.then(|| verification_report_lines(&verified));
        let pdf_bytes = match durero_pdf::render_with_style_and_fonts_and_report(
            &pdf_doc,
            &verified.values,
            &numbering,
            base_dir.as_deref(),
            ttf_path.as_deref(),
            theme == "dark",
            size_pt,
            margin,
            &pdf_style,
            local_fonts,
            verification_report_lines.as_deref(),
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                if error.contains("error[D0902]") || error.contains("error[D0903]") {
                    if let Some(line) = unicode_error_line(&src, &error) {
                        eprintln!("{error}\n  --> {path}:{line}:1");
                    } else {
                        eprintln!("{error}\n  --> {path}");
                    }
                } else {
                    eprintln!("error[PLA-24]: no se pudo preparar la tipografía PDF: {error}");
                }
                return EXIT_DOCUMENT;
            }
        };
        pdf_name = Some(format!("{}.pdf", stem));
        if timings {
            report_time(
                format,
                "pdf",
                t_pdf.elapsed().as_secs_f64() * 1000.0,
                &mut timing_values,
            );
        }
        pdf_for_stats = Some(pdf_bytes);
    }

    let mut font_outputs = Vec::<(String, &[u8])>::new();
    for (role, primary_name, _) in TEMPLATE_FONT_OUTPUTS {
        if let Some(asset) = resolved_assets.as_ref().and_then(|assets| assets.get(role)) {
            font_outputs.push((primary_name.to_owned(), asset.bytes.as_slice()));
        }
        let fallbacks = match role {
            "font.body" => style_overrides
                .as_ref()
                .map(|style| &style.fonts.body_fallbacks),
            "font.heading" => style_overrides
                .as_ref()
                .map(|style| &style.fonts.heading_fallbacks),
            "font.caption" => style_overrides
                .as_ref()
                .map(|style| &style.fonts.caption_fallbacks),
            "font.mono" => style_overrides
                .as_ref()
                .map(|style| &style.fonts.mono_fallbacks),
            _ => None,
        };
        if let Some(fallbacks) = fallbacks {
            let role_name = role.strip_prefix("font.").unwrap_or(role);
            for index in 1..=fallbacks.len() {
                let asset_key = format!("font.{role_name}.fallback.{index}");
                if let Some(asset) = resolved_assets
                    .as_ref()
                    .and_then(|assets| assets.get(&asset_key))
                {
                    font_outputs.push((
                        format!("fonts/durero-font-{role_name}-fallback-{index}.ttf"),
                        asset.bytes.as_slice(),
                    ));
                }
            }
        }
    }
    let font_artifacts: Vec<output::Artifact<'_>> = font_outputs
        .iter()
        .map(|(name, bytes)| output::Artifact { name, bytes })
        .collect();
    let mut artifacts = vec![output::Artifact {
        name: &html_name,
        bytes: html.as_bytes(),
    }];
    artifacts.extend(font_artifacts);
    if let (Some(name), Some(bytes)) = (&pdf_name, &pdf_for_stats) {
        artifacts.push(output::Artifact { name, bytes });
    }
    if let Err(error) = output::publish(&dir, &artifacts) {
        eprintln!("durero: no se pudieron publicar las salidas de forma segura: {error}");
        return EXIT_IO;
    }
    if format == OutputFormat::Human {
        println!("{} HTML emitido: {}", ok_tag, html_path.display());
        if let Some(name) = &pdf_name {
            println!("{} PDF emitido: {}", ok_tag, dir.join(name).display());
        }
    }

    if format == OutputFormat::Human {
        println!(
            "{} documento verificado: {} interpolación(es), {} contrato(s), 0 transcripciones a mano",
            ok_tag,
            syn.interps.len(),
            syn.contracts.len() + syn.type_contracts.len()
        );
    }
    let stats_value = if stats {
        Some(collect_stats(&parsed, &syn, pdf_for_stats.as_deref()))
    } else {
        None
    };
    if format == OutputFormat::Human {
        if let Some(stats_value) = stats_value {
            print_stats(path, stats_value);
        }
    }
    if timings {
        report_time(
            format,
            "total",
            t_all.elapsed().as_secs_f64() * 1000.0,
            &mut timing_values,
        );
    }
    if format == OutputFormat::Json {
        emit_report_json(
            "compile",
            path,
            stats_value,
            &timing_values,
            &verified,
            &syn,
            trace_values,
        );
    }
    EXIT_OK
}

/// En el render de Ábada el encabezado es `--> contexto:línea:col`; se
/// sustituye la línea por la del `.dur`.
fn relabel_span_line(rendered: &str, dur_line: u32) -> String {
    let mut out = String::new();
    let mut relabeled = false;
    for line in rendered.lines() {
        if !relabeled {
            if let Some(idx) = line.find("--> ") {
                // forma: "--> módulo > función > sentencia:12:3"
                let head = &line[..idx];
                let target = &line[idx + 4..];
                if let Some(colon) = target.rfind(':') {
                    if let Some(colon2) = target[..colon].rfind(':') {
                        let ctx = &target[..colon2];
                        let col = &target[colon + 1..];
                        out.push_str(&format!("{}--> {}:{}:{}", head, ctx, dur_line, col));
                        out.push('\n');
                        relabeled = true;
                        continue;
                    }
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn source_excerpt(path: &str, line: u32, col: Option<u32>) -> Option<String> {
    let source = std::fs::read_to_string(path).ok()?;
    let text = source.lines().nth(line.checked_sub(1)? as usize)?;
    let expanded = expand_tabs(text);
    let mut out = format!("   |\n{:>3} | {}\n", line, expanded);
    if let Some(col) = col {
        let prefix: String = text.chars().take(col.saturating_sub(1) as usize).collect();
        let caret_col = expand_tabs(&prefix).chars().count();
        out.push_str(&format!("   | {}^\n", " ".repeat(caret_col)));
    }
    Some(out.trim_end().to_owned())
}

fn expand_tabs(text: &str) -> String {
    let mut expanded = String::new();
    let mut column = 0usize;
    for ch in text.chars() {
        if ch == '\t' {
            let spaces = 4 - column % 4;
            expanded.push_str(&" ".repeat(spaces));
            column += spaces;
        } else {
            expanded.push(ch);
            column += 1;
        }
    }
    expanded
}
