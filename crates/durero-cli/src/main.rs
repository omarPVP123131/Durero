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
             flags: --check · --stats · --timings · --typography-report · --format human|json · --embed · --no-color · --theme light|dark · --page-size A4|A5|B5 · --margin <pt>\n\
             · --ttf <fuente.ttf>   incrusta un subconjunto de la fuente en el PDF\n\
             · --template-file <archivo.durt>   valida y carga una plantilla personalizada\n\
             otros: durero init [dir] · durero check|fmt|watch|serve <archivo.dur> · durero lsp · durero pdfinfo <archivo.pdf> [--tounicode] · durero --version\n\n\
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

/// HER-08: cuentas de un documento (se llama al final del pipeline con lo ya verificado).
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
        contracts: syn.contracts.len(),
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

fn emit_report_json(command: &str, path: &str, stats: Option<Stats>, timings_ms: &[(String, f64)]) {
    let mut fields = vec![
        "\"schema_version\":1".to_string(),
        format!("\"command\":{}", json_string(command)),
        format!("\"document\":{}", json_string(path)),
    ];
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
            eprintln!("error[D0101]: el documento no verifica — Ábada rechazó los números\n");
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
                eprintln!();
            }
            eprintln!("El documento NO se emite.");
            return EXIT_DOCUMENT;
        }
        verify::VerifyOutcome::ContractViolated { results } => {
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
        verify::VerifyOutcome::EvalError {
            code,
            msg,
            dur_line,
        } => {
            match dur_line {
                Some(l) => eprintln!("error[{}]: {}\n  --> {}:{}", code, msg, path, l),
                None => eprintln!("error[{}]: {}", code, msg),
            }
            return EXIT_DOCUMENT;
        }
    };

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
            emit_report_json("check", path, stats_value, &timing_values);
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
            emit_report_json("compile", path, stats_value, &timing_values);
        }
        return EXIT_OK;
    }
    let t_html = Instant::now();
    let html = render_html(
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
        let pdf_bytes = match durero_pdf::render_with_style_and_fonts(
            &parsed,
            &verified.values,
            &numbering,
            base_dir.as_deref(),
            ttf_path.as_deref(),
            theme == "dark",
            size_pt,
            margin,
            &pdf_style,
            local_fonts,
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
            ok_tag, syn.interps.len(), syn.contracts.len()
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
        emit_report_json("compile", path, stats_value, &timing_values);
    }
    EXIT_OK
}

/// En el render de Ábada el encabezado es `--> contexto:línea:col`; se
/// sustituye la línea por la del `.dur`.
fn relabel_span_line(rendered: &str, dur_line: u32) -> String {
    let mut out = String::new();
    for line in rendered.lines() {
        if let Some(idx) = line.find("--> ") {
            // forma: "-- > mod > fn x > stmt:12:3"
            let head = &line[..idx];
            let target = &line[idx + 4..];
            if let Some(colon) = target.rfind(':') {
                if let Some(colon2) = target[..colon].rfind(':') {
                    let ctx = &target[..colon2];
                    let col = &target[colon + 1..];
                    out.push_str(&format!("{}--> {}:{}:{}", head, ctx, dur_line, col));
                    out.push('\n');
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// OUT-05: `--embed` — la figura como `data:` URI base64 (un solo archivo).
fn data_uri(src: &str, base_dir: Option<&Path>) -> Option<String> {
    let p = match base_dir {
        Some(d) if !d.as_os_str().is_empty() => d.join(src),
        _ => PathBuf::from(src),
    };
    let bytes = std::fs::read(&p).ok()?;
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    };
    Some(format!("data:{};base64,{}", mime, b64(&bytes)))
}

/// Base64 propio (RFC 4648), sin dependencias.
fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            T[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[(b[2] & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub(crate) fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Render de una secuencia en línea → HTML: texto, marcas, interpolaciones,
/// referencias y fórmulas.
pub(crate) struct Ctx<'a> {
    values: &'a BTreeMap<String, String>,
    labels: &'a BTreeMap<String, String>,
    /// notas al pie en orden de aparición: (número, contenido)
    notes: std::cell::RefCell<Vec<(usize, Vec<doc::Inline>)>>,
    /// RFC-0004: referencias y numeración de citas
    refs: BTreeMap<String, String>,
    numbering: &'a doc::Numbering,
    template: doc::Template,
}

pub(crate) fn inline_html(inlines: &[doc::Inline], cx: &Ctx) -> String {
    let mut out = String::new();
    for inl in inlines {
        match inl {
            doc::Inline::Text(t) => out.push_str(&html_escape(t)),
            doc::Inline::Code(c) => out.push_str(&format!("<code>{}</code>", html_escape(c))),
            doc::Inline::Bold(v) => {
                out.push_str(&format!("<strong>{}</strong>", inline_html(v, cx)))
            }
            doc::Inline::Italic(v) => out.push_str(&format!("<em>{}</em>", inline_html(v, cx))),
            doc::Inline::Link { text, href } => out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                html_escape(href),
                inline_html(text, cx)
            )),
            doc::Inline::Interp {
                name, thousands, ..
            } => {
                let raw = cx.values.get(name).cloned().unwrap_or_else(|| "¿?".into());
                out.push_str(&format!(
                    "<span class=\"v\">{}</span>",
                    html_escape(&doc::present(&raw, *thousands))
                ));
            }
            doc::Inline::Ref { label, .. } => {
                let num = cx.labels.get(label).cloned().unwrap_or_default();
                let display = if num.is_empty() { label.clone() } else { num };
                out.push_str(&format!(
                    "<a class=\"ref\" href=\"#{}\">{}</a>",
                    html_escape(label),
                    html_escape(&display)
                ));
            }
            doc::Inline::Math { node, .. } => {
                out.push_str(&format!("<span class=\"m\">{}</span>", math_html(node, cx)));
            }
            doc::Inline::Footnote { content, .. } => {
                let mut notes = cx.notes.borrow_mut();
                let n = notes.len() + 1;
                notes.push((n, content.clone()));
                out.push_str(&format!(
                    "<sup class=\"fnref\"><a href=\"#fn-{n}\" id=\"fnref-{n}\">[{n}]</a></sup>"
                ));
            }
            doc::Inline::Cite { key, locator, .. } => {
                let shown = doc::cite_display(key, locator, cx.template, cx.numbering, &cx.refs);
                out.push_str(&format!(
                    "<span class=\"cite\"><a href=\"#ref-{}\">{}</a></span>",
                    html_escape(key),
                    html_escape(&shown)
                ));
            }
        }
    }
    out
}

/// Fórmula en línea → HTML plano (subconjunto TeX: itálica, ^, _, frac, sqrt).
pub(crate) fn math_html(node: &doc::math::MathNode, cx: &Ctx) -> String {
    use doc::math::MathNode as M;
    let rec = |n: &M| math_html(n, cx);
    match node {
        M::Row(v) => v.iter().map(rec).collect(),
        M::Ident(s) => format!("<i>{}</i>", html_escape(s)),
        M::Number(s) | M::Op(s) | M::Text(s) => html_escape(s),
        M::Greek(s) | M::Symbol(s) => html_escape(s),
        M::Frac(a, b) => format!("<span class=\"frac\"><span>{}</span><span>{}</span></span>", rec(a), rec(b)),
        M::Sqrt(x) => format!("<span class=\"sqrt\">√<span>{}</span></span>", rec(x)),
        M::Script { base, sup, sub } => {
            let mut s = rec(base);
            if let Some(x) = sub {
                s.push_str(&format!("<sub>{}</sub>", rec(x)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("<sup>{}</sup>", rec(x)));
            }
            s
        }
        M::BigOp { kind, sup, sub } => {
            let g = match kind.as_str() {
                "sum" => "∑",
                "prod" => "∏",
                _ => "∫",
            };
            let mut s = g.to_string();
            if let Some(x) = sub {
                s.push_str(&format!("<sub>{}</sub>", rec(x)));
            }
            if let Some(x) = sup {
                s.push_str(&format!("<sup>{}</sup>", rec(x)));
            }
            s
        }
        M::Interp { name } => {
            let raw = cx.values.get(name).cloned().unwrap_or_else(|| "?".into());
            format!("<span class=\"v\">{}</span>", html_escape(&raw))
        }
        M::Space(em) => {
            if *em > 0.0 { "&thinsp;".to_string() } else { String::new() }
        }
        M::Delimited { left, right, body } => format!("<span class=\"math-delimited\"><span class=\"math-delim\">{}</span>{}<span class=\"math-delim\">{}</span></span>", html_escape(left), rec(body), html_escape(right)),
        M::Grid { env, rows } => {
            let mut html = String::from("<span class=\"math-grid\">");
            if env == "bmatrix" { html.push_str("<span class=\"math-delim\">[</span>"); }
            if env == "pmatrix" { html.push_str("<span class=\"math-delim\">(</span>"); }
            html.push_str("<table class=\"math-matrix\"><tbody>");
            for row in rows {
                html.push_str("<tr>");
                for (i, cell) in row.iter().enumerate() {
                    let class = if env == "aligned" && i == 0 { " class=\"math-left\"" } else { "" };
                    html.push_str(&format!("<td{}>{}</td>", class, rec(cell)));
                }
                html.push_str("</tr>");
            }
            html.push_str("</tbody></table>");
            if env == "bmatrix" { html.push_str("<span class=\"math-delim\">]</span>"); }
            if env == "pmatrix" { html.push_str("<span class=\"math-delim\">)</span>"); }
            html.push_str("</span>");
            html
        }
    }
}

pub(crate) fn decimal_widths(
    t: &doc::TableBlock,
    column: usize,
    values: &BTreeMap<String, String>,
    labels: &BTreeMap<String, String>,
) -> (usize, usize) {
    let mut left = 0usize;
    let mut right = 0usize;
    for row in &t.rows {
        if let Some(cell) = row.get(column) {
            let raw = doc::plain_text_in(cell, values, labels);
            if raw.chars().any(|c| c.is_ascii_digit())
                && raw
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ' '))
            {
                let (a, b) = raw.trim().split_once('.').unwrap_or((raw.trim(), ""));
                left = left.max(a.chars().count());
                right = right.max(b.chars().count());
            }
        }
    }
    (left, right)
}

pub(crate) fn html_decimal_cell(raw: &str, left: usize, right: usize) -> String {
    let raw = raw.trim();
    if !raw.chars().any(|c| c.is_ascii_digit())
        || !raw
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ' '))
    {
        return html_escape(raw);
    }
    let (whole, frac, has_dot) = match raw.split_once('.') {
        Some((a, b)) => (a, b, true),
        None => (raw, "", false),
    };
    let dot = if has_dot {
        "."
    } else {
        "<span class=\"dec-dot\" aria-hidden=\"true\">.</span>"
    };
    format!("<span class=\"decimal-cell\"><span class=\"dec-int\" style=\"width:{}ch\">{}</span>{}<span class=\"dec-frac\" style=\"width:{}ch\">{}</span></span>", left, html_escape(whole), dot, right, html_escape(frac))
}

fn html_block_identity(block: &doc::Block) -> (&'static str, Option<&str>, Option<u8>) {
    match block {
        doc::Block::Heading(heading) => (
            match heading.level {
                1 => "h1",
                2 => "h2",
                3 => "h3",
                _ => "h4",
            },
            heading.label.as_deref(),
            Some(heading.level),
        ),
        doc::Block::Paragraph(paragraph) => (
            "paragraph",
            paragraph
                .theorem
                .as_ref()
                .and_then(|mark| mark.label.as_deref()),
            None,
        ),
        doc::Block::Math(math) => ("math", math.label.as_deref(), None),
        doc::Block::Table(_) => ("table", None, None),
        doc::Block::Figure(figure) => ("figure", figure.label.as_deref(), None),
        doc::Block::List(_) => ("list", None, None),
        doc::Block::References(_) => ("reference", None, None),
        doc::Block::Quote(_) => ("quote", None, None),
        doc::Block::Note(_) => ("note", None, None),
        doc::Block::Code(_) | doc::Block::Calc(_) => ("code", None, None),
        doc::Block::Assert(_) => ("note", None, None),
    }
}

fn html_column_reset_marker() -> String {
    String::from("<div class=\"durt-column-reset\" aria-hidden=\"true\"></div>")
}

fn html_column_slot_markers(column: u8) -> String {
    if column <= 1 {
        return String::new();
    }
    let mut markers = html_column_reset_marker();
    for _ in 1..column {
        markers.push_str("<div class=\"durt-column-step\" aria-hidden=\"true\"></div>");
    }
    markers
}

fn html_column_placement(
    column: u8,
    span: u8,
    available_columns: u8,
    is_cover: bool,
) -> Option<(String, String)> {
    if is_cover
        || column == 0
        || span == 0
        || u16::from(column) + u16::from(span) - 1 > u16::from(available_columns)
        || (column == 1 && span == 1)
    {
        return None;
    }
    let attrs = if span == 1 {
        format!(" data-durt-column=\"{column}\"")
    } else {
        format!(" data-durt-column=\"{column}\" data-durt-column-span=\"{span}\"")
    };
    let markers = if span > 1 {
        html_column_reset_marker()
    } else {
        html_column_slot_markers(column)
    };
    Some((attrs, markers))
}

fn html_design_attrs(
    v2: bool,
    component: &str,
    label: Option<&str>,
    heading_level: Option<u8>,
    occurrence: u32,
    is_last: bool,
    within: Option<&str>,
) -> String {
    if !v2 {
        return String::new();
    }
    let mut attrs = format!(
        " data-durt-component=\"{}\" data-durt-occurrence=\"{}\" data-durt-occurrence-parity=\"{}\"",
        component,
        occurrence,
        if occurrence % 2 == 0 { "even" } else { "odd" },
    );
    if occurrence == 1 {
        attrs.push_str(" data-durt-first=\"true\"");
    }
    if is_last {
        attrs.push_str(" data-durt-last=\"true\"");
    }
    if let Some(label) = label {
        attrs.push_str(&format!(" data-durt-label=\"{}\"", html_escape(label)));
    }
    if let Some(level) = heading_level {
        attrs.push_str(&format!(" data-durt-heading-level=\"{level}\""));
    }
    if let Some(within) = within {
        attrs.push_str(&format!(" data-durt-within=\"{}\"", html_escape(within)));
    }
    attrs
}

#[allow(clippy::too_many_arguments)] // rendering options retained as explicit parameters
fn render_html(
    docm: &doc::Document,
    values: &BTreeMap<String, String>,
    syn: &synth::Synthesis,
    numbering: &doc::Numbering,
    embed: bool,
    base_dir: Option<&Path>,
    theme: &str,
    theme_explicit: bool,
    page_size: Option<&str>,
    margin: Option<f64>,
    style: Option<&template::StyleOverrides>,
) -> String {
    let cx = Ctx {
        values,
        labels: &numbering.labels,
        notes: std::cell::RefCell::new(Vec::new()),
        refs: doc::reference_map(docm),
        numbering,
        template: docm.template,
    };
    let mut body = String::new();
    let mut cover = String::new();
    let mut cover_placements = Vec::<(i32, usize, String)>::new();
    let mut ordered_body_placements = Vec::<(i32, usize, String)>::new();
    let has_cover_region = style.is_some_and(|style| {
        style
            .layout
            .regions
            .values()
            .any(|region| region.role == Some(template::RegionRole::Cover))
    });
    let v2_design = style.is_some_and(|style| style.design.version == 2);

    if let Some(t) = &docm.meta.title {
        let attrs = html_design_attrs(v2_design, "title", None, None, 1, true, None);
        cover.push_str(&format!(
            "<h1 class=\"doc\"{attrs}>{}</h1>\n",
            inline_html(t, &cx)
        ));
    }
    let mut by: Vec<String> = Vec::new();
    if let Some(a) = &docm.meta.author {
        by.push(inline_html(a, &cx));
    }
    if let Some(d) = &docm.meta.date {
        by.push(inline_html(d, &cx));
    }
    if !by.is_empty() {
        let attrs = html_design_attrs(v2_design, "byline", None, None, 1, true, None);
        cover.push_str(&format!(
            "<p class=\"byline\"{attrs}>{}</p>\n",
            by.join(" · ")
        ));
    }

    if numbering.toc.len() >= 2 {
        let attrs = html_design_attrs(v2_design, "toc", None, None, 1, true, None);
        cover.push_str(&format!(
            "<nav class=\"toc\"{attrs}><div class=\"toc-title\">Índice</div><ol>\n"
        ));
        for e in &numbering.toc {
            cover.push_str(&format!(
                "<li class=\"l{}\"><a href=\"#{}\"><span class=\"n\">{}</span> {}</a></li>\n",
                e.level,
                html_escape(&e.anchor),
                html_escape(&e.number),
                inline_html(&e.title, &cx)
            ));
        }
        cover.push_str("</ol></nav>\n");
    }
    if !has_cover_region {
        body.push_str(&cover);
    }

    let mut component_totals = BTreeMap::<String, u32>::new();
    for block in &docm.blocks {
        if matches!(block, doc::Block::Calc(_) | doc::Block::Assert(_)) {
            continue;
        }
        let (component, _, _) = html_block_identity(block);
        *component_totals.entry(component.to_owned()).or_default() += 1;
    }
    let mut component_seen = BTreeMap::<String, u32>::new();
    let table_head_total = component_totals.get("table").copied().unwrap_or_default();
    let mut table_head_seen = 0u32;
    let table_caption_total = docm
        .blocks
        .iter()
        .filter(|block| matches!(block, doc::Block::Table(table) if table.caption.is_some()))
        .count() as u32;
    let mut table_caption_seen = 0u32;
    let table_row_total = docm
        .blocks
        .iter()
        .map(|block| match block {
            doc::Block::Table(table) => table.rows.len() as u32,
            _ => 0,
        })
        .sum::<u32>();
    let mut table_row_seen = 0u32;
    let figure_caption_total = docm
        .blocks
        .iter()
        .filter(|block| matches!(block, doc::Block::Figure(figure) if figure.caption.as_ref().or(figure.title.as_ref()).is_some_and(|text| !text.is_empty())))
        .count() as u32;
    let mut figure_caption_seen = 0u32;
    let mut section_stack = Vec::<(u8, String)>::new();
    for (block_index, block) in docm.blocks.iter().enumerate() {
        let block_output_start = body.len();
        let (component, label, heading_level) = html_block_identity(block);
        let within = section_stack
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let is_visual_block = !matches!(block, doc::Block::Calc(_) | doc::Block::Assert(_));
        let occurrence = component_seen.entry(component.to_owned()).or_default();
        if is_visual_block {
            *occurrence += 1;
        }
        let is_last = is_visual_block
            && *occurrence
                == component_totals
                    .get(component)
                    .copied()
                    .unwrap_or(*occurrence);
        let mut durt_attrs = html_design_attrs(
            v2_design,
            component,
            label,
            heading_level,
            *occurrence,
            is_last,
            (!within.is_empty()).then_some(within.as_str()),
        );
        let resolved_placement = style.map(|style| {
            style.design.resolve_style(template::StyleContext {
                component,
                label,
                heading_level,
                within: (!within.is_empty()).then_some(within.as_str()),
                occurrence: *occurrence,
                is_last,
            })
        });
        let placement_region = resolved_placement
            .as_ref()
            .and_then(|resolved| resolved.region.as_deref());
        let placement_is_cover = placement_region.is_some_and(|region| {
            style.is_some_and(|style| {
                style
                    .layout
                    .regions
                    .get(region)
                    .is_some_and(|layout| layout.role == Some(template::RegionRole::Cover))
            })
        });
        let body_columns = style
            .and_then(|style| {
                style
                    .layout
                    .regions
                    .get("body")
                    .and_then(|layout| layout.columns)
                    .or(style.layout.body_columns)
            })
            .unwrap_or(1);
        let available_columns = placement_region
            .and_then(|region| {
                style
                    .and_then(|style| style.layout.regions.get(region))
                    .and_then(|layout| layout.columns)
            })
            .unwrap_or(body_columns);
        if is_visual_block
            && resolved_placement.as_ref().is_some_and(|resolved| {
                resolved.column.unwrap_or(1) == 1
                    && resolved
                        .column_span
                        .is_some_and(|span| span > 1 && span == available_columns)
            })
        {
            durt_attrs.push_str(" data-durt-column-span=\"all\"");
        } else if let Some((column_attrs, column_markers)) = resolved_placement
            .as_ref()
            .filter(|_| is_visual_block)
            .and_then(|resolved| {
                html_column_placement(
                    resolved.column.unwrap_or(1),
                    resolved.column_span.unwrap_or(1),
                    available_columns,
                    placement_is_cover,
                )
            })
        {
            durt_attrs.push_str(&column_attrs);
            body.push_str(&column_markers);
        }
        match block {
            doc::Block::Heading(h) => {
                let tag = format!("h{}", h.level + 1);
                let anchor = match &h.label {
                    Some(l) => l.clone(),
                    None => format!(
                        "sec-{}",
                        h.number.clone().unwrap_or_default().replace('.', "-")
                    ),
                };
                let num = match &h.number {
                    Some(n) => format!("<span class=\"hn\">{}</span> ", html_escape(n)),
                    None => String::new(),
                };
                body.push_str(&format!(
                    "<{0} id=\"{1}\"{2}>{3}{4}</{0}>\n",
                    tag,
                    html_escape(&anchor),
                    durt_attrs,
                    num,
                    inline_html(&h.content, &cx),
                ));
            }
            doc::Block::Paragraph(p) => {
                if let Some(mark) = &p.theorem {
                    let id = mark
                        .label
                        .as_ref()
                        .map(|l| format!(" id=\"{}\"", html_escape(l)))
                        .unwrap_or_default();
                    let number = mark.number.as_deref().unwrap_or("?");
                    body.push_str(&format!(
                        "<p class=\"theorem theorem-{}\"{}{}><strong>{} {}.</strong> {}</p>\n",
                        match mark.kind {
                            doc::TheoremKind::Theorem => "theorem",
                            doc::TheoremKind::Lemma => "lemma",
                            doc::TheoremKind::Definition => "definition",
                        },
                        id,
                        durt_attrs,
                        mark.kind.spanish(),
                        html_escape(number),
                        inline_html(&p.content, &cx)
                    ));
                } else {
                    body.push_str(&format!(
                        "<p{durt_attrs}>{}</p>\n",
                        inline_html(&p.content, &cx)
                    ));
                }
            }
            doc::Block::Math(m) => {
                let num = match &m.number {
                    Some(n) => format!("<span class=\"mn\">{}</span>", html_escape(n)),
                    None => String::new(),
                };
                let anchor = match &m.label {
                    Some(l) => format!(" id=\"{}\"", html_escape(l)),
                    None => String::new(),
                };
                body.push_str(&format!(
                    "<div class=\"eq\"{0}{1}><span class=\"eqbody\">{2}</span>{3}</div>\n",
                    anchor,
                    durt_attrs,
                    math_html(&m.ast, &cx),
                    num
                ));
            }
            doc::Block::List(l) => {
                let tag = if l.ordered { "ol" } else { "ul" };
                body.push_str(&format!("<{tag}{durt_attrs}>\n"));
                for item in &l.items {
                    body.push_str(&format!("<li>{}</li>\n", inline_html(item, &cx)));
                }
                body.push_str(&format!("</{tag}>\n"));
            }
            doc::Block::Table(t) => {
                body.push_str(&format!("<table{durt_attrs}>\n"));
                if let Some(caption) = &t.caption {
                    table_caption_seen += 1;
                    let caption_attrs = html_design_attrs(
                        v2_design,
                        "table-caption",
                        None,
                        None,
                        table_caption_seen,
                        table_caption_seen == table_caption_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!(
                        "<caption{caption_attrs}><strong>Tabla {}.</strong> {}</caption>\n",
                        t.number.as_deref().unwrap_or("?"),
                        inline_html(caption, &cx)
                    ));
                }
                table_head_seen += 1;
                let head_attrs = html_design_attrs(
                    v2_design,
                    "table-head",
                    None,
                    None,
                    table_head_seen,
                    table_head_seen == table_head_total,
                    (!within.is_empty()).then_some(within.as_str()),
                );
                body.push_str("<thead>\n<tr>");
                for (c, cell) in t.header.iter().enumerate() {
                    let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                        doc::Align::Left => "",
                        doc::Align::Right => " class=\"r\"",
                        doc::Align::Center => " class=\"c\"",
                        doc::Align::Decimal => " class=\"d\"",
                    };
                    body.push_str(&format!(
                        "<th{al}{head_attrs}>{}</th>",
                        inline_html(cell, &cx)
                    ));
                }
                body.push_str("</tr>\n</thead>\n<tbody>\n");
                for row in &t.rows {
                    table_row_seen += 1;
                    let row_attrs = html_design_attrs(
                        v2_design,
                        "table-row",
                        None,
                        None,
                        table_row_seen,
                        table_row_seen == table_row_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!("<tr{row_attrs}>"));
                    for (c, cell) in row.iter().enumerate() {
                        let al = match t.align.get(c).copied().unwrap_or(doc::Align::Left) {
                            doc::Align::Left => "",
                            doc::Align::Right => " class=\"r\"",
                            doc::Align::Center => " class=\"c\"",
                            doc::Align::Decimal => " class=\"d\"",
                        };
                        let content = if t.align.get(c) == Some(&doc::Align::Decimal) {
                            let raw = doc::plain_text_in(cell, cx.values, cx.labels);
                            let (left, right) = decimal_widths(t, c, cx.values, cx.labels);
                            html_decimal_cell(&raw, left, right)
                        } else {
                            inline_html(cell, &cx)
                        };
                        body.push_str(&format!("<td{al}>{}</td>", content));
                    }
                    body.push_str("</tr>\n");
                }
                body.push_str("</tbody>\n</table>\n");
                if let Some(source) = &t.source {
                    body.push_str(&format!(
                        "<p class=\"table-source\">Fuente: {}</p>\n",
                        inline_html(source, &cx)
                    ));
                }
            }
            doc::Block::Figure(f) => {
                let num = f.number.clone().unwrap_or_default();
                body.push_str(&format!("<figure{durt_attrs}>\n"));
                if let Some(src) = &f.source {
                    let alt = f.alt.clone().unwrap_or_default();
                    let uri = if embed {
                        data_uri(src, base_dir).unwrap_or_else(|| src.clone())
                    } else {
                        src.clone()
                    };
                    body.push_str(&format!(
                        "<img src=\"{}\" alt=\"{}\" style=\"width:{}%\">\n",
                        html_escape(&uri),
                        html_escape(&alt),
                        (f.width * 100.0).round() as i32
                    ));
                }
                let cap: Vec<doc::Inline> = match (&f.caption, &f.title) {
                    (Some(c), _) => c.clone(),
                    (None, Some(t)) => t.clone(),
                    _ => Vec::new(),
                };
                if !cap.is_empty() {
                    let anchor = match &f.label {
                        Some(l) => format!(" id=\"{}\"", html_escape(l)),
                        None => String::new(),
                    };
                    figure_caption_seen += 1;
                    let caption_attrs = html_design_attrs(
                        v2_design,
                        "figure-caption",
                        f.label.as_deref(),
                        None,
                        figure_caption_seen,
                        figure_caption_seen == figure_caption_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    body.push_str(&format!(
                        "<figcaption{}{}><span class=\"figlabel\">Figura {}</span> {}</figcaption>\n",
                        anchor,
                        caption_attrs,
                        html_escape(&num),
                        inline_html(&cap, &cx)
                    ));
                }
                body.push_str("</figure>\n");
            }
            doc::Block::References(_) => {
                // RFC-0004: la lista de referencias compuesta al estilo de la plantilla
                let entries = doc::references_ordered(docm, docm.template, numbering);
                body.push_str(&format!(
                    "<section class=\"references\"{durt_attrs}>\n<h2 class=\"refhead\">"
                ));
                body.push_str(match docm.template {
                    doc::Template::Ieee => "References",
                    _ => "Referencias",
                });
                body.push_str("</h2>\n<ol class=\"reflist\">\n");
                let reference_total = entries.len() as u32;
                for (index, (key, text, num)) in entries.into_iter().enumerate() {
                    let reference_attrs = html_design_attrs(
                        v2_design,
                        "reference",
                        Some(&key),
                        None,
                        index as u32 + 1,
                        index as u32 + 1 == reference_total,
                        (!within.is_empty()).then_some(within.as_str()),
                    );
                    let (shown, prefix) = match docm.template {
                        doc::Template::Apa => (text.clone(), String::new()),
                        _ => (text.clone(), format!("[{}] ", num)),
                    };
                    body.push_str(&format!(
                        "<li id=\"ref-{}\"{}>{}{}</li>\n",
                        html_escape(&key),
                        reference_attrs,
                        html_escape(&prefix),
                        html_escape(&shown)
                    ));
                }
                body.push_str("</ol>\n</section>\n");
            }
            doc::Block::Quote(q) => {
                body.push_str(&format!("<blockquote class=\"quote\"{durt_attrs}>\n"));
                for paragraph in &q.paragraphs {
                    body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                body.push_str("</blockquote>\n");
            }
            doc::Block::Note(n) => {
                body.push_str(&format!(
                    "<aside class=\"note\" role=\"note\"{durt_attrs}>\n"
                ));
                if let Some(title) = &n.title {
                    body.push_str(&format!("<strong>{}</strong>\n", inline_html(title, &cx)));
                }
                for paragraph in &n.paragraphs {
                    body.push_str(&format!("<p>{}</p>\n", inline_html(paragraph, &cx)));
                }
                body.push_str("</aside>\n");
            }
            doc::Block::Code(c) => {
                let class = c
                    .language
                    .as_ref()
                    .map(|lang| format!(" class=\"language-{}\"", html_escape(lang)))
                    .unwrap_or_default();
                body.push_str(&format!(
                    "<pre{durt_attrs}><code{class}>{}</code></pre>\n",
                    html_escape(&c.code)
                ));
            }
            doc::Block::Calc(_) | doc::Block::Assert(_) => {}
        }
        if let doc::Block::Heading(heading) = block {
            while section_stack
                .last()
                .is_some_and(|(level, _)| *level >= heading.level)
            {
                section_stack.pop();
            }
            let section_name = heading
                .label
                .clone()
                .unwrap_or_else(|| match heading.level {
                    1 => "section".into(),
                    2 => "subsection".into(),
                    3 => "subsubsection".into(),
                    _ => "heading".into(),
                });
            section_stack.push((heading.level, section_name));
        }
        let targets_cover = placement_region.is_some_and(|region| {
            style.is_some_and(|style| {
                style
                    .layout
                    .regions
                    .get(region)
                    .is_some_and(|layout| layout.role == Some(template::RegionRole::Cover))
            })
        });
        if targets_cover && block_output_start < body.len() {
            cover_placements.push((
                resolved_placement
                    .as_ref()
                    .and_then(|resolved| resolved.order)
                    .unwrap_or(block_index as i32),
                block_index,
                body.split_off(block_output_start),
            ));
        } else if (placement_region.is_none()
            || placement_region.is_some_and(|region| {
                style.is_some_and(|style| {
                    style
                        .layout
                        .regions
                        .get(region)
                        .is_some_and(|layout| layout.role == Some(template::RegionRole::Body))
                })
            }))
            && resolved_placement
                .as_ref()
                .is_some_and(|resolved| resolved.order.is_some())
            && block_output_start < body.len()
        {
            let order = resolved_placement
                .as_ref()
                .and_then(|resolved| resolved.order)
                .unwrap_or(block_index as i32);
            ordered_body_placements.push((order, block_index, body.split_off(block_output_start)));
        }
    }
    cover_placements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    for (_, _, fragment) in cover_placements {
        cover.push_str(&fragment);
    }
    ordered_body_placements.sort_by_key(|(order, source_index, _)| (*order, *source_index));
    for (_, _, fragment) in ordered_body_placements {
        body.push_str(&fragment);
    }

    // notas al pie, en orden de cita
    {
        let notes = cx.notes.borrow();
        if !notes.is_empty() {
            body.push_str("<section class=\"footnotes\">\n<hr>\n<ol>\n");
            for (n, content) in notes.iter() {
                body.push_str(&format!(
                    "<li id=\"fn-{}\">{} <a class=\"fnback\" href=\"#fnref-{}\" aria-label=\"Volver a la llamada\">\u{21A9}</a></li>\n",
                    n,
                    inline_html(content, &cx),
                    n
                ));
            }
            body.push_str("</ol>\n</section>\n");
        }
    }

    let contracts: Vec<String> = syn
        .contracts
        .iter()
        .map(|c| match &c.name {
            Some(n) => format!(
                "<li><code>{}</code> <span class=\"cname\">{}</span></li>",
                html_escape(&c.expr),
                html_escape(n)
            ),
            None => format!("<li><code>{}</code></li>", html_escape(&c.expr)),
        })
        .collect();
    let vars: Vec<String> = syn
        .interps
        .iter()
        .map(|(name, _)| {
            format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>",
                html_escape(name),
                html_escape(values.get(name).map(|s| s.as_str()).unwrap_or("?")),
            )
        })
        .collect();

    let style_css = style
        .map(|style| template_style_css(style, docm.template, theme_explicit, page_size, margin))
        .unwrap_or_default();
    let has_layout = style.is_some_and(|style| {
        style.layout.body_columns.is_some()
            || style.layout.body_gap_pt.is_some()
            || style.layout.flow.is_some()
            || !style.layout.regions.is_empty()
    });
    let header_region = style.and_then(|style| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(template::RegionRole::Header))
    });
    let footer_region = style.and_then(|style| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(template::RegionRole::Footer))
    });
    let mut main_content = String::new();
    if let Some(style) = style {
        main_content.push_str(&design_ornament_svg(
            &style.design,
            style.page_width_pt.unwrap_or(612.0),
            style.page_height_pt.unwrap_or(792.0),
            "background",
        ));
    }
    if has_cover_region {
        let attrs = html_design_attrs(v2_design, "cover", None, None, 1, true, None);
        main_content.push_str(&format!("<section class=\"durt-cover-region\"{attrs}>"));
        main_content.push_str(&cover);
        main_content.push_str("</section>");
    }
    if has_layout {
        main_content.push_str("<section class=\"durt-body-region\">");
    }
    if let Some(region) = header_region {
        if region.rect_pt.is_some() {
            let title = docm
                .meta
                .title
                .as_ref()
                .map(|title| inline_html(title, &cx))
                .unwrap_or_default();
            let attrs = html_design_attrs(v2_design, "header", None, None, 1, true, None);
            main_content.push_str(&format!(
                "<div class=\"durt-header-region\"{attrs}>{}<span class=\"durt-page-number\"></span></div>",
                title
            ));
        }
    }
    main_content.push_str(&body);
    if footer_region.is_some_and(|region| region.rect_pt.is_some()) {
        let attrs = html_design_attrs(v2_design, "footer", None, None, 1, true, None);
        main_content.push_str(&format!(
            "<div class=\"durt-footer-region\"{attrs}><span class=\"durt-page-number\"></span></div>"
        ));
    }
    let main_attrs = html_design_attrs(v2_design, "body", None, None, 1, true, None);
    if let Some(style) = style {
        main_content.push_str(&design_ornament_svg(
            &style.design,
            style.page_width_pt.unwrap_or(612.0),
            style.page_height_pt.unwrap_or(792.0),
            "foreground",
        ));
    }
    if has_layout {
        main_content.push_str("</section>");
    }
    format!(
        "<!doctype html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n\
<title>Documento verificable</title>\n<style>{}{}{}{}{}{}</style>\n</head>\n<body class=\"template-{} theme-{}\">\n\
<main{main_attrs}>\n{}</main>\n\
<footer>\n<details><summary>Verificación (Durero {}, Ábada rc.1)</summary>\n\
<p>Los valores de este documento no se transcribieron: fueron calculados y verificados por Ábada antes de componerse.</p>\n\
<table><thead><tr><th>valor</th><th>rénder exacto</th></tr></thead><tbody>{}</tbody></table>\n\
<p>Contratos editoriales (si alguno hubiera fallado, este documento no existiría):</p><ul>{}</ul>\n\
</details>\n</footer>\n</body>\n</html>\n",
        CSS,
        template_css(docm.template),
        theme_css(theme),
        style_css,
        page_size_css(page_size),
        margin_css(margin),
        docm.template.name(),
        theme,
        main_content,
        env!("CARGO_PKG_VERSION"),
        vars.join("\n"),
        contracts.join("\n"),
    )
}

fn design_region_css(design: &template::DesignModel, scope: &str) -> String {
    let ids: std::collections::BTreeSet<String> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("region.")?
                .split_once('.')
                .map(|(id, _)| id.to_owned())
        })
        .collect();
    let mut css = String::new();
    for id in ids {
        let role = match design.get(&format!("region.{id}.role")) {
            Some(Value::String(role)) => role.as_str(),
            _ => continue,
        };
        let class = match role {
            "cover" => "durt-cover-region",
            "body" => "durt-body-region",
            "header" => "durt-header-region",
            "footer" => "durt-footer-region",
            _ => continue,
        };
        let side = match design.get(&format!("region.{id}.border_side")) {
            Some(Value::String(side)) => match side.as_str() {
                "top" | "right" | "bottom" | "left" => Some(side.as_str()),
                _ => None,
            },
            _ => None,
        };
        let mut declarations = BTreeMap::<&str, String>::new();
        if let Some(Value::String(color)) = design.get(&format!("region.{id}.background")) {
            if let Some(color) = parse_css_hex(color) {
                declarations.insert("background-color", color);
            }
        }
        if let Some(Value::Number(width)) = design.get(&format!("region.{id}.border_width_pt")) {
            declarations.insert(
                match side {
                    Some(side) => match side {
                        "top" => "border-top-width",
                        "right" => "border-right-width",
                        "bottom" => "border-bottom-width",
                        _ => "border-left-width",
                    },
                    None => "border-width",
                },
                format!("{width}pt"),
            );
            declarations.insert("border-style", "solid".into());
        }
        if let Some(Value::String(color)) = design.get(&format!("region.{id}.border_color")) {
            if let Some(color) = parse_css_hex(color) {
                declarations.insert(
                    match side {
                        Some(side) => match side {
                            "top" => "border-top-color",
                            "right" => "border-right-color",
                            "bottom" => "border-bottom-color",
                            _ => "border-left-color",
                        },
                        None => "border-color",
                    },
                    color,
                );
            }
        }
        if declarations.is_empty() {
            continue;
        }
        css.push_str(&format!("{scope} .{class} {{"));
        for (property, value) in declarations {
            css.push_str(&format!(" {property}: {value};"));
        }
        css.push('}');
    }
    css
}

/// Genera CSS solo desde tokens tipados; no evalúa ni interpola texto del `.durt`.
fn template_style_css(
    style: &template::StyleOverrides,
    profile: doc::Template,
    theme_explicit: bool,
    page_size: Option<&str>,
    margin: Option<f64>,
) -> String {
    let mut css = String::new();
    if style
        .design
        .iter()
        .any(|(key, _)| key.starts_with("ornament."))
    {
        css.push_str(".durt-ornaments{position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none}.durt-ornaments-background{z-index:-1}.durt-ornaments-foreground{z-index:10}\n@media print{.durt-ornaments{width:100%;height:100%}}\n");
    }
    let scope = format!("body.template-{}", profile.name());
    for (key, output_name, family) in TEMPLATE_FONT_OUTPUTS {
        let (primary, fallbacks) = match key {
            "font.body" => (style.fonts.body.as_ref(), &style.fonts.body_fallbacks),
            "font.heading" => (style.fonts.heading.as_ref(), &style.fonts.heading_fallbacks),
            "font.caption" => (style.fonts.caption.as_ref(), &style.fonts.caption_fallbacks),
            "font.mono" => (style.fonts.mono.as_ref(), &style.fonts.mono_fallbacks),
            _ => (None, &style.fonts.body_fallbacks),
        };
        if primary.is_none() {
            continue;
        }
        css.push_str(&format!(
            "@font-face {{ font-family: '{}'; src: url('{}') format('truetype'); font-weight: normal; font-style: normal; font-display: swap; }}",
            family, output_name
        ));
        let role = key.strip_prefix("font.").unwrap_or(key);
        let mut families = vec![format!("'{}'", family)];
        for index in 1..=fallbacks.len() {
            let fallback_family = format!("{}Fallback{}", family, index);
            let filename = format!("fonts/durero-font-{role}-fallback-{index}.ttf");
            css.push_str(&format!(
                "@font-face {{ font-family: '{}'; src: url('{}') format('truetype'); font-weight: normal; font-style: normal; font-display: swap; }}",
                fallback_family, filename
            ));
            families.push(format!("'{}'", fallback_family));
        }
        let generic = if key == "font.mono" {
            "monospace"
        } else {
            "sans-serif"
        };
        let stack = format!("{}, {}", families.join(", "), generic);
        let rule = match key {
            "font.body" => format!("{} main {{ font-family: {}; }}", scope, stack),
            "font.heading" => format!("{} h1.doc, {} h1:not(.doc), {} h2, {} h3, {} h4, {} .refhead {{ font-family: {}; }}", scope, scope, scope, scope, scope, scope, stack),
            "font.caption" => format!("{} figure figcaption, {} table caption {{ font-family: {}; }}", scope, scope, stack),
            "font.mono" => format!("{} code, {} pre {{ font-family: {}; }}", scope, scope, stack),
            _ => String::new(),
        };
        css.push_str(&rule);
    }
    let (base_width, base_height) = durero_pdf::default_page_size(profile);
    let (base_columns, base_gap) = durero_pdf::default_body_columns(profile);
    let default_margins = durero_pdf::default_page_margins(profile);
    let cli_size = match page_size {
        Some("A4") => Some((595.28, 841.89)),
        Some("A5") => Some((419.53, 595.28)),
        Some("B5") => Some((499.84, 708.66)),
        _ => None,
    };
    let width = cli_size
        .map(|size| size.0)
        .or(style.page_width_pt)
        .unwrap_or(base_width);
    let height = cli_size
        .map(|size| size.1)
        .or(style.page_height_pt)
        .unwrap_or(base_height);
    if style.page_width_pt.is_some() || style.page_height_pt.is_some() {
        css.push_str(&format!(
            "@page {{ size: {:.2}pt {:.2}pt; }}",
            style.page_width_pt.unwrap_or(base_width),
            style.page_height_pt.unwrap_or(base_height)
        ));
    }
    if let Some([top, right, bottom, left]) = style.margins_pt {
        css.push_str(&format!(
            "@page {{ margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}",
            top, right, bottom, left
        ));
    }

    let region = |role| {
        style
            .layout
            .regions
            .values()
            .find(|region| region.role == Some(role))
    };
    let body_region = region(template::RegionRole::Body);
    let cover_region = region(template::RegionRole::Cover);
    let header_region = region(template::RegionRole::Header);
    let footer_region = region(template::RegionRole::Footer);
    let has_layout = style.layout.body_columns.is_some()
        || style.layout.body_gap_pt.is_some()
        || style.layout.flow.is_some()
        || !style.layout.regions.is_empty();

    let margins_for_rect = |[x, y, w, h]: [f64; 4]| [y, width - x - w, height - y - h, x];
    let body_margins = if let Some(margin) = margin {
        [margin; 4]
    } else if let Some(rect) = body_region.and_then(|region| region.rect_pt) {
        margins_for_rect(rect)
    } else {
        style.margins_pt.unwrap_or(default_margins)
    };
    if has_layout {
        css.push_str(&format!(
            "@page durero-body {{ size: {:.2}pt {:.2}pt; margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}",
            width, height, body_margins[0], body_margins[1], body_margins[2], body_margins[3]
        ));
        let columns = body_region
            .and_then(|region| region.columns)
            .or(style.layout.body_columns)
            .map(usize::from)
            .unwrap_or(base_columns);
        let gap = body_region
            .and_then(|region| region.gap_pt)
            .or(style.layout.body_gap_pt)
            .unwrap_or(base_gap);
        css.push_str(&format!(
            ".durt-body-region {{ page: durero-body; column-count: {}; column-gap: {:.2}pt; }}",
            columns, gap
        ));
        css.push_str(
            ".durt-body-region [data-durt-column-span=\"all\"] { column-span: all; break-inside: avoid; page-break-inside: avoid; } .durt-body-region .durt-column-reset { display: block; height: 0; margin: 0; padding: 0; break-before: page; page-break-before: always; } .durt-body-region .durt-column-step { display: block; height: 0; margin: 0; padding: 0; break-before: column; } .durt-body-region [data-durt-column] { break-inside: avoid; page-break-inside: avoid; }",
        );
        for column in 1..=columns {
            for span in 2..=columns.saturating_sub(column - 1) {
                let width_percent = 100.0 * span as f64 / columns as f64;
                let width_gap = gap * (columns - span) as f64 / columns as f64;
                let offset_percent = 100.0 * (column as f64 - 1.0) / columns as f64;
                let offset_gap = gap * (column as f64 - 1.0) / columns as f64;
                css.push_str(&format!(
                    ".durt-body-region [data-durt-column=\"{column}\"][data-durt-column-span=\"{span}\"] {{ column-span: all; width: calc({width_percent:.4}% - {width_gap:.2}pt); margin-left: calc({offset_percent:.4}% + {offset_gap:.2}pt); box-sizing: border-box; break-inside: avoid; page-break-inside: avoid; }}"
                ));
            }
        }
    }
    if let Some([x, y, w, h]) = cover_region.and_then(|region| region.rect_pt) {
        let cover_margins = margins_for_rect([x, y, w, h]);
        css.push_str(&format!(
            "@page durero-cover {{ size: {:.2}pt {:.2}pt; margin: {:.2}pt {:.2}pt {:.2}pt {:.2}pt; }}.durt-cover-region {{ page: durero-cover; break-after: page; page-break-after: always; }}",
            width, height, cover_margins[0], cover_margins[1], cover_margins[2], cover_margins[3]
        ));
    }
    if let Some([x, y, w, h]) = header_region.and_then(|region| region.rect_pt) {
        css.push_str(&format!(
            ".durt-body-region .durt-header-region {{ position: fixed; left: {:.2}pt; top: {:.2}pt; width: {:.2}pt; height: {:.2}pt; }}",
            x, y, w, h
        ));
    }
    if let Some([x, y, w, h]) = footer_region.and_then(|region| region.rect_pt) {
        css.push_str(&format!(
            ".durt-body-region .durt-footer-region {{ position: fixed; left: {:.2}pt; top: {:.2}pt; width: {:.2}pt; height: {:.2}pt; text-align: center; }}",
            x, y, w, h
        ));
    }
    if header_region.is_some() || footer_region.is_some() {
        css.push_str(".durt-page-number::before { content: counter(page); }");
    }
    if style.layout.flow == Some(template::LayoutFlow::SectionBreak) {
        css.push_str(".durt-body-region h2:not(:first-of-type) { break-before: page; page-break-before: always; }");
    }
    css.push_str(&design_region_css(&style.design, &scope));

    // El modo oscuro explícito conserva su paleta de contraste; coincide con PDF.
    if !theme_explicit {
        let scope = format!("body.template-{}", profile.name());
        if let Some(color) = style.palette.background {
            css.push_str(&format!(
                "{} {{ background-color: {}; }}",
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.ink {
            css.push_str(&format!(
                "{}, {} main {{ color: {}; }}",
                scope,
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.accent {
            css.push_str(&format!(
                "{} h1.doc, {} h1:not(.doc), {} h2, {} h3, {} h4, {} a, {} .figlabel {{ color: {}; }}",
                scope, scope, scope, scope, scope, scope, scope, css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.soft {
            css.push_str(&format!(
                "{} .byline, {} figcaption {{ color: {}; }}",
                scope,
                scope,
                css_rgb(color)
            ));
        }
        if let Some(color) = style.palette.rule {
            let color = css_rgb(color);
            css.push_str(&format!(
                "{} h1.doc, {} h2, {} figure, {} table, {} th, {} td, {} blockquote {{ border-color: {}; }}",
                scope, scope, scope, scope, scope, scope, scope, color
            ));
        }
    }
    css.push_str(&design_component_css(&style.design, &scope));
    css
}

fn design_component_css(design: &template::DesignModel, scope: &str) -> String {
    let selectors: BTreeMap<&str, &str> = [
        ("page", "body"),
        ("body", "main"),
        ("title", "h1.doc"),
        ("byline", ".byline"),
        ("h1", "h2"),
        ("h2", "h3"),
        ("h3", "h4"),
        ("h4", "h4"),
        ("paragraph", "p"),
        ("list", "ul, ol"),
        ("quote", "blockquote"),
        ("note", ".theorem"),
        ("code", "pre, code"),
        ("table", "table"),
        ("table-head", "thead th"),
        ("table-row", "tbody tr"),
        ("table-caption", "table caption"),
        ("figure", "figure"),
        ("figure-caption", "figcaption"),
        ("footnote", ".footnotes"),
        ("reference", ".references"),
        ("link", "a"),
        ("math", ".eq"),
        ("header", ".durt-header-region"),
        ("footer", ".durt-footer-region"),
        ("rule", "hr"),
        ("toc", ".toc"),
        ("cover", ".durt-cover-region"),
    ]
    .into_iter()
    .collect();
    let mut grouped = BTreeMap::<String, BTreeMap<&'static str, String>>::new();
    for (key, value) in design.iter() {
        let Some(rest) = key.strip_prefix("style.") else {
            continue;
        };
        let Some((component, property)) = rest.split_once('.') else {
            continue;
        };
        let Some(base_selector) = selectors.get(component) else {
            continue;
        };
        let selector = if component == "page" {
            scope.to_owned()
        } else if matches!(property, "fit" | "width_pt") && component == "figure" {
            format!("{scope} {base_selector} img")
        } else {
            format!("{scope} {base_selector}")
        };
        let Some((property_name, mut css_value)) = design_property_css(property, value) else {
            continue;
        };
        if property == "width_pt" {
            css_value.push_str(" !important");
        }
        let declarations = grouped.entry(selector).or_default();
        declarations.insert(property_name, css_value);
        if property == "border_width_pt" {
            declarations.insert("border-style", "solid".into());
        }
    }
    let mut selector_rules =
        Vec::<(usize, i32, String, String, BTreeMap<&'static str, String>)>::new();
    let selector_names: std::collections::BTreeSet<_> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("selector.")?
                .split_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect();
    for name in selector_names {
        let mut predicates = Vec::new();
        for (field, attribute) in [
            ("component", "data-durt-component"),
            ("label", "data-durt-label"),
            ("within", "data-durt-within"),
        ] {
            if let Some(Value::String(value)) = design.get(&format!("selector.{name}.{field}")) {
                let operator = if field == "within" { "~=" } else { "=" };
                predicates.push(format!(
                    "[{attribute}{operator}\"{}\"]",
                    css_string_literal(value)
                ));
            }
        }
        if let Some(Value::Number(level)) = design.get(&format!("selector.{name}.heading_level")) {
            predicates.push(format!("[data-durt-heading-level=\"{:.0}\"]", level));
        }
        if let Some(Value::String(occurrence)) = design.get(&format!("selector.{name}.occurrence"))
        {
            let predicate = match occurrence.as_str() {
                "first" => "[data-durt-first]".to_owned(),
                "last" => "[data-durt-last]".to_owned(),
                "odd" | "even" => format!("[data-durt-occurrence-parity=\"{occurrence}\"]"),
                index => format!("[data-durt-occurrence=\"{index}\"]"),
            };
            predicates.push(predicate);
        }
        if predicates.is_empty() {
            continue;
        }
        let target = format!("{scope} {}", predicates.join(""));
        let Some(Value::String(style_name)) = design.get(&format!("selector.{name}.style")) else {
            continue;
        };
        let figure_selector = matches!(
            design.get(&format!("selector.{name}.component")),
            Some(Value::String(component)) if component == "figure"
        );
        let mut declarations_by_target = BTreeMap::<String, BTreeMap<&'static str, String>>::new();
        for (property, value) in design.named_style(style_name) {
            if let Some((css_name, mut css_value)) = design_property_css(&property, &value) {
                if property == "width_pt" {
                    css_value.push_str(" !important");
                }
                let property_target =
                    if figure_selector && matches!(property.as_str(), "width_pt" | "fit") {
                        format!("{target} img")
                    } else {
                        target.clone()
                    };
                let declarations = declarations_by_target.entry(property_target).or_default();
                declarations.insert(css_name, css_value);
                if property == "border_width_pt" {
                    declarations.insert("border-style", "solid".into());
                }
            }
        }
        if declarations_by_target.is_empty() {
            continue;
        }
        let specificity = [
            "component",
            "label",
            "heading_level",
            "within",
            "occurrence",
        ]
        .iter()
        .filter(|field| design.get(&format!("selector.{name}.{field}")).is_some())
        .count();
        let priority = match design.get(&format!("selector.{name}.priority")) {
            Some(Value::Number(n)) => *n as i32,
            _ => 0,
        };
        for (target, declarations) in declarations_by_target {
            selector_rules.push((specificity, priority, name.clone(), target, declarations));
        }
    }
    selector_rules.sort_by(|a, b| (a.0, a.1, &a.2, &a.3).cmp(&(b.0, b.1, &b.2, &b.3)));

    let mut css = String::new();
    for (selector, declarations) in grouped {
        css.push_str(&selector);
        css.push_str(" {");
        for (name, value) in declarations {
            css.push_str(&format!(" {name}: {value};"));
        }
        css.push('}');
    }
    for (_, _, _, selector, declarations) in selector_rules {
        css.push_str(&selector);
        css.push_str(" {");
        for (name, value) in declarations {
            css.push_str(&format!(" {name}: {value};"));
        }
        css.push('}');
    }
    css
}

fn design_ornament_svg(
    design: &template::DesignModel,
    page_width: f64,
    page_height: f64,
    target_layer: &str,
) -> String {
    let names: std::collections::BTreeSet<String> = design
        .iter()
        .filter_map(|(key, _)| {
            key.strip_prefix("ornament.")?
                .split_once('.')
                .map(|(name, _)| name.to_owned())
        })
        .collect();
    let mut shapes = String::new();
    for name in names {
        let layer = match design.get(&format!("ornament.{name}.layer")) {
            Some(Value::String(layer)) => layer.as_str(),
            _ => "foreground",
        };
        if layer != target_layer {
            continue;
        }
        let kind = match design.get(&format!("ornament.{name}.kind")) {
            Some(Value::String(kind)) => kind.as_str(),
            _ => continue,
        };
        let Some(Value::NumberList(rect)) = design.get(&format!("ornament.{name}.rect_pt")) else {
            continue;
        };
        if rect.len() != 4 {
            continue;
        }
        let [x, y, width, height] = [rect[0], rect[1], rect[2], rect[3]];
        let color = |property: &str| match design.get(&format!("ornament.{name}.{property}")) {
            Some(Value::String(value)) => parse_css_hex(value).unwrap_or_else(|| "none".into()),
            _ => "none".into(),
        };
        let fill = color("fill");
        let stroke = color("stroke");
        let stroke_width = match design.get(&format!("ornament.{name}.stroke_width_pt")) {
            Some(Value::Number(width)) => *width,
            _ => 1.0,
        };
        let shape = match kind {
            "line" => format!(
                "<line x1=\"{x}\" y1=\"{y}\" x2=\"{}\" y2=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
                x + width,
                y + height
            ),
            "rect" => format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
            ),
            "circle" => format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{stroke_width}\"/>",
                x + width / 2.0,
                y + height / 2.0,
                width.min(height) / 2.0
            ),
            _ => continue,
        };
        shapes.push_str(&shape);
    }
    if shapes.is_empty() {
        return String::new();
    }
    format!(
        "<svg aria-hidden=\"true\" class=\"durt-ornaments durt-ornaments-{target_layer}\" viewBox=\"0 0 {page_width} {page_height}\" width=\"{page_width}pt\" height=\"{page_height}pt\" preserveAspectRatio=\"none\">{shapes}</svg>"
    )
}

fn design_property_css(property: &str, value: &Value) -> Option<(&'static str, String)> {
    let (name, css_value) = match (property, value) {
        ("size_pt", Value::Number(n)) => ("font-size", format!("{n}pt")),
        ("weight", Value::Number(n)) => ("font-weight", format!("{n:.0}")),
        ("leading_ratio", Value::Number(n)) => ("line-height", format!("{n}")),
        ("tracking_pt", Value::Number(n)) => ("letter-spacing", format!("{n}pt")),
        ("indent_pt", Value::Number(n)) => ("text-indent", format!("{n}pt")),
        ("space_before_pt", Value::Number(n)) => ("margin-top", format!("{n}pt")),
        ("space_after_pt", Value::Number(n)) => ("margin-bottom", format!("{n}pt")),
        ("border_width_pt", Value::Number(n)) => ("border-width", format!("{n}pt")),
        ("radius_pt", Value::Number(n)) => ("border-radius", format!("{n}pt")),
        ("width_pt", Value::Number(n)) => ("width", format!("{n}pt")),
        ("padding_pt" | "margin_pt", Value::NumberList(values)) if values.len() == 4 => (
            if property == "padding_pt" {
                "padding"
            } else {
                "margin"
            },
            values
                .iter()
                .map(|n| format!("{n}pt"))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        ("color" | "background" | "border_color", Value::String(color)) => (
            match property {
                "color" => "color",
                "background" => "background-color",
                _ => "border-color",
            },
            parse_css_hex(color)?,
        ),
        ("align", Value::String(align)) => (
            "text-align",
            match align.as_str() {
                "left" | "center" | "right" | "justify" | "start" | "end" => align.clone(),
                _ => return None,
            },
        ),
        ("fit", Value::String(fit)) if matches!(fit.as_str(), "contain" | "cover") => {
            ("object-fit", fit.clone())
        }
        _ => return None,
    };
    Some((name, css_value))
}

fn css_string_literal(value: &str) -> String {
    let mut escaped = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
            escaped.push(ch);
        } else {
            escaped.push('\\');
            escaped.push_str(&format!("{:x} ", ch as u32));
        }
    }
    escaped
}

fn parse_css_hex(value: &str) -> Option<String> {
    let digits = value.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", digits.to_ascii_lowercase()))
}

fn css_rgb(color: template::Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue)
}

/// Tema oscuro común para las plantillas; la paleta PDF se configura por separado.
fn theme_css(theme: &str) -> &'static str {
    if theme == "dark" {
        r#"
body.theme-dark { background: #0e1520; color: #e7edf5; color-scheme: dark; }
body.theme-dark main { color: #e7edf5; }
body.theme-dark h1, body.theme-dark h2, body.theme-dark h3, body.theme-dark strong { color: #8fc1ff; }
body.theme-dark a { color: #9bcaff; }
body.theme-dark table, body.theme-dark th, body.theme-dark td { border-color: #435166; }
body.theme-dark blockquote, body.theme-dark .byline { color: #b6c3d4; }
body.theme-dark footer { color: #c1ccda; }
"#
    } else {
        ""
    }
}

fn margin_css(margin: Option<f64>) -> String {
    margin
        .map(|m| format!("@page {{ margin: {:.2}pt; }}", m))
        .unwrap_or_default()
}

fn page_size_css(page_size: Option<&str>) -> &'static str {
    match page_size {
        Some("A4") => "@page { size: A4; }",
        Some("A5") => "@page { size: A5; }",
        Some("B5") => "@page { size: B5; }",
        _ => "",
    }
}

/// CSS extra por plantilla (SPEC §12).
fn template_css(t: doc::Template) -> &'static str {
    match t {
        doc::Template::Article => "",
        doc::Template::Magazine => {
            r#"
body.template-magazine { background: #f3efe6; }
body.template-magazine main { max-width: 980px; columns: 2; column-gap: 2.6rem; font-family: 'Times New Roman', Times, Georgia, serif; }
body.template-magazine h1.doc { column-span: all; font-size: 3.6rem; line-height: 1.02; text-transform: uppercase; letter-spacing: -.01em; border-top: 10px solid #16130f; padding-top: .35em; color: #16130f; }
body.template-magazine .byline { column-span: all; text-transform: uppercase; letter-spacing: .12em; font-size: .72rem; font-weight: 700; border-top: 2px solid #b02323; width: 6rem; padding-top: .5rem; margin: 0 0 2.2rem; color: #16130f; }
body.template-magazine .toc { column-span: all; border-top: 3px solid #16130f; border-bottom: 1px solid #16130f; margin-top: 0; }
body.template-magazine h2 { color: #b02323; font-size: 1.55rem; text-transform: uppercase; letter-spacing: .02em; border-bottom: 2px solid #b02323; padding-bottom: .15em; margin-top: 1.2em; column-span: none; }
body.template-magazine h2 + p::first-letter { float: left; font-size: 3.9em; line-height: .82; padding: .05em .08em 0 0; color: #b02323; font-weight: 700; }
body.template-magazine p { text-align: justify; hyphens: auto; }
body.template-magazine figure { margin: 1.2rem 0; }
body.template-magazine figcaption { border-top: 1px solid #16130f; padding-top: .3rem; font-size: .82rem; }
body.template-magazine .figlabel { color: #b02323; font-weight: 700; text-transform: uppercase; letter-spacing: .04em; margin-right: .3em; }
"#
        }
        doc::Template::Apa => {
            r#"
body.template-apa { background: #fff; }
body.template-apa main { max-width: 720px; font-family: 'Times New Roman', Times, serif; font-size: 12pt; line-height: 2; }
body.template-apa h1.doc { text-align: center; font-size: 12pt; font-weight: 700; margin: 0 0 .5em; }
body.template-apa .byline { text-align: center; font-size: 12pt; margin-bottom: 2em; font-family: 'Times New Roman', Times, serif; }
body.template-apa h2, body.template-apa h3, body.template-apa h4 { font-size: 12pt; margin: 0; }
body.template-apa h2 { text-align: center; font-weight: 700; }
body.template-apa h3 { font-weight: 700; text-align: left; }
body.template-apa h4 { font-weight: 400; font-style: italic; }
body.template-apa p { text-align: left; text-indent: .5in; margin: 0; }
body.template-apa .toc, body.template-apa nav.toc { display: none; }
body.template-apa figcaption { font-size: 12pt; }
body.template-apa .figlabel { font-weight: 700; font-style: italic; }
"#
        }
        doc::Template::Ieee => {
            r#"
body.template-ieee { background: #fff; }
body.template-ieee main { max-width: 900px; columns: 2; column-gap: 1.6rem; font-family: 'Times New Roman', Times, serif; font-size: 10pt; }
body.template-ieee h1.doc { column-span: all; text-align: center; font-size: 24pt; font-family: 'Times New Roman', Times, serif; margin: .4em 0 .2em; }
body.template-ieee .byline { column-span: all; text-align: center; font-style: italic; font-size: 11pt; margin-bottom: 1.4em; font-family: 'Times New Roman', Times, serif; }
body.template-ieee h2 { text-align: center; font-size: 10pt; font-variant: small-caps; font-weight: 400; margin: .9em 0 .3em; }
body.template-ieee h3 { font-style: italic; font-weight: 400; font-size: 10pt; }
body.template-ieee h4 { font-style: italic; font-size: 10pt; }
body.template-ieee p { text-align: justify; text-indent: 1.2em; margin: 0 0 .35em; hyphens: auto; }
body.template-ieee .toc { display: none; }
body.template-ieee figure { margin: .8rem 0; }
body.template-ieee figcaption { font-size: 8pt; }
"#
        }
        doc::Template::Letter => {
            r#"
@page { size: A4; margin: 25mm 28mm; }
body.template-letter { background: #fff; color: #202833; }
body.template-letter main { max-width: 690px; margin: 3rem auto; font: 1.08rem/1.55 Georgia, 'Times New Roman', serif; }
body.template-letter h1.doc { color: #1f4772; font-size: 2rem; font-weight: 600; border-bottom: 1px solid #9aafc5; padding-bottom: .45em; margin-bottom: 1.3em; }
body.template-letter .byline { color: #52647a; margin: 0 0 2em; }
body.template-letter h2 { color: #1f4772; font-size: 1.2rem; }
"#
        }
        doc::Template::Memo => {
            r#"
@page { size: A4; margin: 22mm 24mm; }
body.template-memo { background: #fff; color: #202833; }
body.template-memo main { max-width: 760px; margin: 2.5rem auto; font: 1rem/1.5 Arial, Helvetica, sans-serif; }
body.template-memo h1.doc { color: #842f1f; font-size: 1.85rem; text-transform: uppercase; letter-spacing: .06em; border-bottom: 4px solid #842f1f; padding-bottom: .35em; }
body.template-memo .byline { border-top: 1px solid #d6d0cc; padding-top: .75em; margin-bottom: 1.5em; color: #515860; }
body.template-memo h2 { color: #842f1f; font-size: 1.15rem; }
"#
        }
        doc::Template::PosterA0 => {
            r#"
@page { size: 841mm 1189mm; margin: 0; }
body.template-poster-a0 { background: #f3f6fa; color: #142033; }
body.template-poster-a0 main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 5vh 6vw; font: 2.2rem/1.4 Arial, Helvetica, sans-serif; }
body.template-poster-a0 h1.doc { color: #174f91; font-size: 5rem; line-height: 1.08; border-bottom: 8px solid #2676c9; padding-bottom: .25em; }
body.template-poster-a0 h2 { color: #174f91; font-size: 3.4rem; border-bottom: 2px solid #bdd1e8; }
body.template-poster-a0 h3 { color: #2676c9; font-size: 2.6rem; }
body.template-poster-a0 footer { display: none; }
"#
        }
        doc::Template::PosterA1 => {
            r#"
@page { size: 594mm 841mm; margin: 0; }
body.template-poster-a1 { background: #f3f6fa; color: #142033; }
body.template-poster-a1 main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 5vh 6vw; font: 1.65rem/1.4 Arial, Helvetica, sans-serif; }
body.template-poster-a1 h1.doc { color: #174f91; font-size: 3.8rem; line-height: 1.08; border-bottom: 6px solid #2676c9; padding-bottom: .25em; }
body.template-poster-a1 h2 { color: #174f91; font-size: 2.7rem; border-bottom: 2px solid #bdd1e8; }
body.template-poster-a1 h3 { color: #2676c9; font-size: 2rem; }
body.template-poster-a1 footer { display: none; }
"#
        }
        doc::Template::Slides => {
            r#"
@page { size: 13.333in 7.5in; margin: 0; }
body.template-slides { background: #f4f7fb; color: #142033; }
body.template-slides main { box-sizing: border-box; width: 100%; min-height: 100vh; padding: 7vh 7vw; font-family: Arial, Helvetica, sans-serif; font-size: 1.55rem; line-height: 1.35; }
body.template-slides h1.doc { color: #174f91; font-size: clamp(2.8rem, 7vw, 5.5rem); line-height: 1.04; border-bottom: 5px solid #2676c9; padding-bottom: .28em; margin: 0 0 .35em; }
body.template-slides .byline { color: #52647a; font-size: 1.25rem; margin: 0 0 2.2em; }
body.template-slides h2 { color: #174f91; font-size: 2.6rem; border-bottom: 2px solid #bdd1e8; padding-bottom: .22em; margin: 0 0 .55em; break-before: page; page-break-before: always; }
body.template-slides h2:first-of-type { break-before: auto; page-break-before: auto; }
body.template-slides h3 { color: #2676c9; font-size: 1.8rem; }
body.template-slides p { max-width: 48em; margin: .4em 0 .8em; }
body.template-slides ul, body.template-slides ol { padding-left: 1.2em; }
body.template-slides li { margin: .25em 0; }
body.template-slides figure { text-align: center; }
body.template-slides img { max-height: 45vh; object-fit: contain; }
body.template-slides footer { display: none; }
"#
        }
        doc::Template::Book => {
            r#"
body.template-book { background: #fbf9f4; }
body.template-book main { max-width: 660px; font-family: Georgia, 'Times New Roman', serif; font-size: 1.08rem; line-height: 1.72; }
body.template-book h1.doc { text-align: center; font-size: 2.5rem; font-weight: 700; margin-top: 1.2em; }
body.template-book .byline { text-align: center; font-style: italic; margin-bottom: 3em; font-family: Georgia, serif; }
body.template-book h2 { font-size: 1.7rem; border-bottom: 1px solid #999; padding-bottom: .15em; }
body.template-book h2 + p::first-letter { float: left; font-size: 3.6em; line-height: .84; padding: .04em .07em 0 0; font-weight: 700; }
body.template-book p { text-align: justify; text-indent: 1.4em; hyphens: auto; }
body.template-book .toc { text-align: left; }
"#
        }
    }
}

pub(crate) const CSS: &str = r#"
body { margin: 0; background: #faf9f7; color: #1a1a1a; font-family: Georgia, 'Times New Roman', serif; }
main { max-width: 700px; margin: 0 auto; padding: 4rem 1.5rem 2rem; font-size: 1.05rem; line-height: 1.65; }
h1, h2, h3, h4 { font-family: Georgia, serif; line-height: 1.2; margin: 1.6em 0 .5em; }
h1.doc { font-size: 2.1rem; letter-spacing: -.01em; margin-top: 0; }
h2 { font-size: 1.5rem; } h3 { font-size: 1.2rem; } h4 { font-size: 1.02rem; }
p { text-align: justify; margin: 0 0 1em; }
.byline { color: #666; font-size: .9rem; margin-bottom: 2.5rem; font-family: ui-sans-serif, system-ui, sans-serif; }
.v { font-family: ui-monospace, 'SF Mono', Consolas, monospace; font-size: .93em; background: #eef0f3; padding: .05em .3em; border-radius: 3px; }
ul, ol { margin: 0 0 1em; padding-left: 1.4em; }
li { margin: .25em 0; }
table { border-collapse: collapse; margin: .8rem 0 1.2rem; width: 100%; font-size: .95rem; }
th { text-align: left; border-bottom: 1.5px solid #333; padding: .3rem .6rem; }
td { border-bottom: 1px solid #ddd; padding: .25rem .6rem; }
th.r, td.r { text-align: right; } th.c, td.c { text-align: center; }
th.d, td.d { text-align: right; font-variant-numeric: tabular-nums; }
.decimal-cell { display: inline-flex; white-space: nowrap; font-variant-numeric: tabular-nums; }
.dec-int { display: inline-block; text-align: right; }
.dec-dot { display: inline-block; width: 1ch; text-align: center; }
.dec-frac { display: inline-block; text-align: left; }
code { font-family: ui-monospace, Consolas, monospace; font-size: .9em; background: #f0f0ee; padding: .05em .25em; border-radius: 3px; }
pre { overflow-x: auto; white-space: pre-wrap; overflow-wrap: anywhere; background: #f3f4f6; border: 1px solid #e1e4e8; border-radius: 4px; padding: .8rem 1rem; margin: 1rem 0; line-height: 1.45; }
pre code { display: block; white-space: inherit; overflow-wrap: inherit; background: transparent; padding: 0; border-radius: 0; font-size: .9em; }
a { color: #1a4d8f; }
.toc { border-top: 1px solid #ddd; border-bottom: 1px solid #ddd; padding: 1rem 0 .6rem; margin: 2rem 0 2.5rem; font-size: .95rem; }
.toc-title { font-family: ui-sans-serif, system-ui, sans-serif; font-size: .78rem; text-transform: uppercase; letter-spacing: .08em; color: #777; margin-bottom: .5rem; }
.toc ol { list-style: none; margin: 0; padding: 0; }
.toc li { margin: .18em 0; }
.toc li.l2 { padding-left: 1.4em; } .toc li.l3 { padding-left: 2.8em; }
.toc a { text-decoration: none; color: #1a1a1a; }
.toc a:hover { color: #1a4d8f; }
.toc .n { display: inline-block; min-width: 2.2em; font-family: ui-monospace, Consolas, monospace; font-size: .85em; color: #666; }
.hn { font-variant-numeric: tabular-nums; color: #555; margin-right: .2em; }
a.ref { text-decoration: none; border-bottom: 1px dotted #1a4d8f; }
.eq { display: flex; align-items: center; justify-content: center; gap: 1rem; margin: 1.4rem 0; position: relative; }
.math-grid { display: inline-flex; align-items: center; vertical-align: middle; }
.math-matrix { display: inline-table; border-collapse: collapse; border: 0; margin: 0 .2em; }
.math-matrix tr, .math-matrix td { border: 0; padding: .08em .35em; }
.math-matrix .math-left { text-align: right; }
.math-delim { font-size: 1.35em; }
.eq .eqbody { flex: 1; text-align: center; font-size: 1.15rem; }
.eq .mn { position: absolute; right: 0; color: #555; font-family: ui-sans-serif, system-ui, sans-serif; font-size: .85rem; }
.m { font-family: Georgia, 'Times New Roman', serif; }
.m i { font-style: italic; }
.frac { display: inline-flex; flex-direction: column; vertical-align: middle; text-align: center; font-size: .85em; line-height: 1.1; }
.frac > span:first-child { border-bottom: .07em solid currentColor; padding: 0 .25em; }
.frac > span:last-child { padding: 0 .25em; }
.sqrt { white-space: nowrap; }
.theorem { border-left: 3px solid #8aa0bb; padding: .45em .8em; background: #f5f7fa; }
blockquote.quote { border-left: 3px solid #8aa0bb; margin: 1rem 0; padding: .15em 0 .15em 1rem; color: #424b55; }
aside.note { display: block; border-left: 4px solid #2676c9; background: #f3f6fa; margin: 1.2rem 0; padding: .7rem 1rem; }
aside.note > strong { display: block; margin-bottom: .35rem; color: #174f91; font-family: ui-sans-serif, system-ui, sans-serif; }
aside.note > p:last-child { margin-bottom: 0; }
table caption { caption-side: top; text-align: left; font-weight: 400; margin-bottom: .35em; }
.table-source { font-size: .86em; color: #626b76; margin-top: .3em; }
.theorem strong { color: #174f91; }
figure { margin: 1.6rem 0; text-align: center; }
figure img { max-width: 100%; height: auto; }
figcaption { font-size: .88rem; color: #444; text-align: left; margin-top: .5rem; }
.figlabel { font-weight: 700; margin-right: .25em; }
sup.fnref { font-size: .7em; line-height: 0; }
sup.fnref a { text-decoration: none; }
.footnotes { margin-top: 3rem; font-size: .86rem; color: #333; }
.footnotes hr { border: 0; border-top: 1px solid #999; width: 30%; margin-left: 0; }
.footnotes ol { padding-left: 1.4em; }
.fnback { margin-left: .4em; text-decoration: none; color: #555; }
.cname { font-family: ui-sans-serif, system-ui, sans-serif; font-size: .78rem; color: #666; }
footer { max-width: 700px; margin: 2rem auto 0; padding: 0 1.5rem 4rem; font-size: .82rem; color: #555; font-family: ui-sans-serif, system-ui, sans-serif; }
details { border-top: 1px solid #ddd; padding: 1rem 0; }
summary { cursor: pointer; font-weight: 600; }
"#;

#[cfg(test)]
mod template_style_tests {
    use super::*;

    fn sample_style() -> template::StyleOverrides {
        template::StyleOverrides {
            page_width_pt: Some(420.0),
            page_height_pt: Some(700.0),
            margins_pt: Some([20.0, 30.0, 40.0, 50.0]),
            palette: template::PaletteOverrides {
                ink: Some(template::Rgb {
                    red: 0x12,
                    green: 0x34,
                    blue: 0x56,
                }),
                accent: Some(template::Rgb {
                    red: 0xab,
                    green: 0xcd,
                    blue: 0xef,
                }),
                background: Some(template::Rgb {
                    red: 0xfa,
                    green: 0xfb,
                    blue: 0xfc,
                }),
                soft: Some(template::Rgb {
                    red: 0x66,
                    green: 0x77,
                    blue: 0x88,
                }),
                rule: Some(template::Rgb {
                    red: 0x99,
                    green: 0xaa,
                    blue: 0xbb,
                }),
            },
            ..template::StyleOverrides::default()
        }
    }

    #[test]
    fn v2_estilos_tipados_generan_css_local_sin_interp_retida() {
        let source = r##"durt_version = 2
extends = "article"
token.color.ink = "#132238"
style.body.size_pt = 10.5
style.body.leading_ratio = 1.42
style.body.color = "$token.color.ink"
style.title.size_pt = 34
style.title.weight = 700
style.title.tracking_pt = -0.3
style.title.align = "center"
style.hero.background = "#F4F1E8"
style.hero.width_pt = 280
selector.hero.component = "figure"
selector.hero.label = "fig:main"
selector.hero.style = "hero"
"##;
        let template = template::parse("style.durt", source)
            .unwrap()
            .validate()
            .unwrap();
        let css = design_component_css(&template.design_model(), "body.template-article");
        assert!(css.contains("font-size: 10.5pt"));
        assert!(css.contains("line-height: 1.42"));
        assert!(css.contains("color: #132238"));
        assert!(css.contains("font-size: 34pt"));
        assert!(css.contains("letter-spacing: -0.3pt"));
        assert!(css.contains("text-align: center"));
        assert!(css.contains("[data-durt-component=\"figure\"][data-durt-label=\"fig\\3a main\"]"));
        assert!(css.contains("background-color: #f4f1e8"));
        assert!(css.contains("img { width: 280pt !important;"));
        assert!(!css.contains("$token"));
    }

    #[test]
    fn placement_html_coloca_columna_arbitraria_con_reinicio_de_pagina() {
        let (attrs, markers) = html_column_placement(3, 1, 4, false).unwrap();
        assert_eq!(attrs, " data-durt-column=\"3\"");
        assert_eq!(markers.matches("durt-column-reset").count(), 1);
        assert_eq!(markers.matches("durt-column-step").count(), 2);
        assert!(html_column_placement(4, 1, 3, false).is_none());
        let (span_attrs, span_markers) = html_column_placement(2, 2, 4, false).unwrap();
        assert_eq!(
            span_attrs,
            " data-durt-column=\"2\" data-durt-column-span=\"2\""
        );
        assert!(span_markers.contains("durt-column-reset"));
        assert!(!span_markers.contains("durt-column-step"));
        assert!(html_column_placement(4, 2, 4, false).is_none());
        assert!(html_column_placement(2, 1, 4, true).is_none());
    }

    #[test]
    fn atributos_html_v2_representan_contexto_y_ocurrencia() {
        let attrs = html_design_attrs(
            true,
            "table-row",
            Some("fila:uno"),
            None,
            3,
            true,
            Some("section-a subsection-b"),
        );
        assert!(attrs.contains("data-durt-component=\"table-row\""));
        assert!(attrs.contains("data-durt-label=\"fila:uno\""));
        assert!(attrs.contains("data-durt-occurrence=\"3\""));
        assert!(attrs.contains("data-durt-occurrence-parity=\"odd\""));
        assert!(attrs.contains("data-durt-last=\"true\""));
        assert!(attrs.contains("data-durt-within=\"section-a subsection-b\""));
        assert!(
            !html_design_attrs(false, "paragraph", None, None, 1, true, None).contains("data-durt")
        );
    }

    #[test]
    fn css_de_tokens_compartidos_emite_geometria_y_colores_tipados() {
        let css = template_style_css(&sample_style(), doc::Template::Article, false, None, None);
        assert!(css.contains("size: 420.00pt 700.00pt"));
        assert!(css.contains("margin: 20.00pt 30.00pt 40.00pt 50.00pt"));
        assert!(css.contains("color: #123456"));
        assert!(css.contains("color: #abcdef"));
        assert!(css.contains("background-color: #fafbfc"));
        assert!(css.contains("color: #667788"));
        assert!(css.contains("border-color: #99aabb"));
    }

    #[test]
    fn css_de_layout_tipado_emite_regiones_columnas_y_saltos() {
        let mut style = sample_style();
        style.layout.body_columns = Some(3);
        style.layout.body_gap_pt = Some(18.0);
        style.layout.flow = Some(template::LayoutFlow::SectionBreak);
        style.layout.regions.insert(
            "body".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Body),
                rect_pt: Some([20.0, 30.0, 360.0, 500.0]),
                columns: Some(2),
                gap_pt: Some(12.0),
            },
        );
        style.layout.regions.insert(
            "cover".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Cover),
                rect_pt: Some([10.0, 20.0, 380.0, 500.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "header".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Header),
                rect_pt: Some([5.0, 10.0, 300.0, 20.0]),
                ..Default::default()
            },
        );
        style.layout.regions.insert(
            "footer".into(),
            template::RegionOverrides {
                role: Some(template::RegionRole::Footer),
                rect_pt: Some([5.0, 550.0, 300.0, 20.0]),
                ..Default::default()
            },
        );
        let css = template_style_css(
            &style,
            doc::Template::Article,
            false,
            Some("A5"),
            Some(12.0),
        );
        assert!(css.contains("@page durero-body { size: 419.53pt 595.28pt; margin: 12.00pt 12.00pt 12.00pt 12.00pt; }"));
        assert!(css.contains(
            ".durt-body-region { page: durero-body; column-count: 2; column-gap: 12.00pt; }"
        ));
        assert!(css.contains(".durt-body-region .durt-column-reset"));
        assert!(css.contains("break-before: page; page-break-before: always"));
        assert!(css.contains(".durt-body-region .durt-column-step"));
        assert!(css.contains("break-before: column"));
        assert!(css.contains("@page durero-cover { size: 419.53pt 595.28pt; margin: 20.00pt 29.53pt 75.28pt 10.00pt; }"));
        assert!(css.contains("left: 5.00pt; top: 10.00pt; width: 300.00pt; height: 20.00pt"));
        assert!(css.contains("content: counter(page)"));
        assert!(css.contains("break-before: page"));
    }

    #[test]
    fn css_de_layout_tipado_emite_geometria_para_span_parcial() {
        let mut style = sample_style();
        style.layout.body_columns = Some(4);
        style.layout.body_gap_pt = Some(12.0);
        let css = template_style_css(&style, doc::Template::Article, false, None, None);
        assert!(css.contains(
            "[data-durt-column=\"2\"][data-durt-column-span=\"2\"] { column-span: all; width: calc(50.0000% - 6.00pt); margin-left: calc(25.0000% + 3.00pt);"
        ));
    }

    #[test]
    fn flags_de_geometria_se_aplican_despues_de_tokens_y_dark_conserva_contraste() {
        let css = format!(
            "{}{}{}",
            template_style_css(&sample_style(), doc::Template::Article, false, None, None),
            page_size_css(Some("A4")),
            margin_css(Some(18.0)),
        );
        assert!(css.rfind("size: A4").unwrap() > css.find("size: 420.00pt").unwrap());
        assert!(css.rfind("margin: 18.00pt").unwrap() > css.find("margin: 20.00pt").unwrap());

        let dark = template_style_css(&sample_style(), doc::Template::Article, true, None, None);
        assert!(!dark.contains("#123456"));
        assert!(!dark.contains("#fafbfc"));
        assert!(dark.contains("size: 420.00pt 700.00pt"));
    }
}
