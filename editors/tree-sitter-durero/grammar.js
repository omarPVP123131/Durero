/**
 * Gramática Tree-sitter del lenguaje .dur (Durero) — HER-18.
 *
 * El lenguaje es orientado a líneas: cada línea es en blanco, comentario
 * (`%`), directiva (palabra clave en columna 1) o prosa. Los bloques se
 * cierran con `end` en columna 1.
 *
 * Los helpers de tree-sitter (`grammar`, `choice`, `seq`, `repeat`, `token`,
 * `alias`, `prec`) se toman del global cuando existe el CLI; si no (Node puro,
 * para validar el archivo sin tree-sitter instalado) se usan stubs mínimos.
 */

const g = globalThis;
const grammar = typeof g.grammar === 'function' ? g.grammar : (o) => o;
const choice = typeof g.choice === 'function' ? g.choice : (...xs) => xs[0];
const seq = typeof g.seq === 'function' ? g.seq : (...xs) => xs;
const repeat = typeof g.repeat === 'function' ? g.repeat : (x) => x;
const optional = typeof g.optional === 'function' ? g.optional : (x) => x;
const token = typeof g.token === 'function' ? g.token : (x) => x;
const alias = typeof g.alias === 'function' ? g.alias : (_x, _y) => _y;
const prec = typeof g.prec === 'function' ? g.prec : (_p, x) => x;

module.exports = grammar({
  name: 'durero',

  extras: ($) => [/[ \t]+/],

  rules: {
    source_file: ($) => repeat($.item),

    item: ($) =>
      choice(
        $.blank_line,
        $.comment_line,
        $.info_line,
        $.template_line,
        $.heading_line,
        $.label_line,
        $.calc_block,
        $.assert_block,
        $.math_block,
        $.table_block,
        $.figure_block,
        $.references_block,
        $.quote_block,
        $.note_block,
        $.code_block,
        $.list_block,
        $.paragraph
      ),

    blank_line: ($) => /\n/,

    comment_line: ($) => token(seq('%', /[^\n]*/)),

    info_line: ($) =>
      seq(choice($.kw_title, $.kw_author, $.kw_date), /[ \t]+/, $.inline_text, /\n/),

    template_line: ($) => seq($.kw_template, /[ \t]+/, $.template_name, /\n/),
    template_name: ($) => choice('article', 'magazine', 'apa', 'ieee', 'book'),

    heading_line: ($) =>
      seq(choice($.kw_section, $.kw_subsection, $.kw_subsubsection), /[ \t]+/, $.inline_text, /\n/),

    label_line: ($) => seq($.kw_label, /[ \t]+/, $.label_name, /\n/),
    label_name: ($) => /[^\s\n][^\n]*/,

    calc_block: ($) => seq($.kw_calc, /\n/, repeat($.prose_line), $.kw_end, /\n/),
    assert_block: ($) => seq($.kw_assert, /[ \t]+/, $.prose_line, /\n/) ,
    math_block: ($) => seq($.kw_math, /\n/, repeat($.prose_line), $.kw_end, /\n/),
    table_block: ($) => seq($.kw_table, /\n/, repeat($.prose_line), $.kw_end, /\n/),
    figure_block: ($) => seq($.kw_figure, /\n/, repeat($.prose_line), $.kw_end, /\n/),
    references_block: ($) => seq($.kw_references, /\n/, repeat($.prose_line), $.kw_end, /\n/),
    quote_block: ($) => seq($.kw_quote, /\n/, repeat($.semantic_line), $.kw_end, /\n/),
    note_block: ($) => seq($.kw_note, optional(seq(/[ \t]+/, $.inline_text)), /\n/, repeat($.semantic_line), $.kw_end, /\n/),
    code_block: ($) => seq($.kw_code, optional(seq(/[ \t]+/, $.language_id)), /\n/, repeat(choice($.code_line, $.blank_line)), $.kw_end, /\n/),
    semantic_line: ($) => choice($.blank_line, $.prose_line),
    code_line: ($) => seq(/[^\n]+/, /\n/),
    language_id: ($) => /[A-Za-z0-9_+#.-]{1,32}/,

    list_block: ($) => repeat1(choice($.unordered_item, $.ordered_item)),
    unordered_item: ($) => seq('-', /[ \t]+/, $.inline_text, /\n/),
    ordered_item: ($) => seq(/[0-9]+\./, /[ \t]+/, $.inline_text, /\n/),

    paragraph: ($) => repeat1($.prose_line),
    prose_line: ($) => seq(/[^\n]+/, /\n/),

    inline_text: ($) =>
      repeat1(
        choice(
          $.bold, $.italic, $.code, $.link, $.interp, $.ref, $.cite, $.math_inline, $.footnote, /[^\n]+/
        )
      ),
    bold: ($) => seq('**', repeat1(/[^*\n]+/), '**'),
    italic: ($) => seq('*', repeat1(/[^*\n]+/), '*'),
    code: ($) => seq('`', repeat1(/[^`\n]+/), '`'),
    link: ($) => seq('[', repeat1(/[^\]\n]+/), '](', repeat1(/[^)\n]+/), ')'),
    interp: ($) => seq('{', /[A-Za-z_][A-Za-z0-9_]*/, optional(seq(':', ',')), '}'),
    ref: ($) => seq('{ref:', /[^}\n]+/, '}'),
    cite: ($) => seq('[@', /[A-Za-z0-9_:.-]+/, optional(seq(',', /[^\]\n]+/)), ']'),
    math_inline: ($) => seq('$', repeat1(/[^$\n]+/), '$'),
    footnote: ($) => seq('[^', repeat1(/[^\]\n]+/), ']'),

    kw_title: ($) => token(prec(1, 'title')),
    kw_author: ($) => token(prec(1, 'author')),
    kw_date: ($) => token(prec(1, 'date')),
    kw_template: ($) => token(prec(1, 'template')),
    kw_section: ($) => token(prec(1, 'section')),
    kw_subsection: ($) => token(prec(1, 'subsection')),
    kw_subsubsection: ($) => token(prec(1, 'subsubsection')),
    kw_label: ($) => token(prec(1, 'label')),
    kw_calc: ($) => token(prec(1, 'calc')),
    kw_assert: ($) => token(prec(1, 'assert')),
    kw_math: ($) => token(prec(1, 'math')),
    kw_table: ($) => token(prec(1, 'table')),
    kw_figure: ($) => token(prec(1, 'figure')),
    kw_references: ($) => token(prec(1, 'references')),
    kw_quote: ($) => token(prec(1, 'quote')),
    kw_note: ($) => token(prec(1, 'note')),
    kw_code: ($) => token(prec(1, 'code')),
    kw_end: ($) => token(prec(1, 'end')),
  },
});
