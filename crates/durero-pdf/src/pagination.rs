//! Paginación determinista de flujos y resolución de anclas físicas.

use super::*;

// ============================================================================
// paginación
// ============================================================================

#[derive(Clone)]
pub(super) enum PK {
    Line {
        spans: Vec<(f64, Seg)>,
        size: f64,
        tracking_pt: f64,
        color: Option<Color>,
        drop: Option<DropCap>,
        tag: Tag,
    },
    Math(MathEl),
    Img {
        idx: usize,
        w: f64,
        h: f64,
    },
    Rect {
        w: f64,
        h: f64,
        color: Color,
    },
}

#[derive(Clone)]
pub(super) struct Placed {
    pub(super) x: f64,
    pub(super) y: f64, // línea base (texto/math) o borde superior (img/rect)
    pub(super) kind: PK,
}

pub(super) struct Page {
    pub(super) placed: Vec<Placed>,
    pub(super) bg: Option<Color>,
    pub(super) cover: bool,
    pub(super) reserve: f64,
}

impl Page {
    pub(super) fn new() -> Page {
        Page {
            placed: Vec::new(),
            bg: None,
            cover: false,
            reserve: 0.0,
        }
    }
}

struct Cursor {
    page: usize,
    col: usize,
    y: f64,
}

/// Posición de un ancla tras paginar (para `{ref}` y bookmarks, RFC-0007).
#[derive(Clone, Copy)]
pub(super) struct AnchorPos {
    pub(super) page: usize,
    pub(super) col: usize,
    pub(super) y: f64,
}

fn replay_table_header(header: &[El], pages: &mut [Page], cur: &mut Cursor, geo: Geo) {
    let colx = geo.col_x(cur.col);
    for el in header {
        match el {
            El::VSpace(v) => cur.y -= v,
            El::Rule {
                x,
                w,
                h,
                color,
                gap,
            } => {
                pages[cur.page].placed.push(Placed {
                    x: colx + x,
                    y: cur.y - h,
                    kind: PK::Rect {
                        w: *w,
                        h: *h,
                        color: *color,
                    },
                });
                cur.y -= h + gap;
            }
            El::Line {
                spans,
                h,
                size,
                tracking_pt,
                gap,
                color,
                background,
                drop,
                tag,
            } => {
                if let Some((background, pad_y)) = background {
                    pages[cur.page].placed.push(Placed {
                        x: colx,
                        y: cur.y - h - pad_y,
                        kind: PK::Rect {
                            w: geo.col_w(),
                            h: h + 2.0 * pad_y,
                            color: *background,
                        },
                    });
                }
                let baseline = cur.y - size * 0.86;
                pages[cur.page].placed.push(Placed {
                    x: colx,
                    y: baseline,
                    kind: PK::Line {
                        spans: spans.clone(),
                        size: *size,
                        tracking_pt: *tracking_pt,
                        color: *color,
                        drop: drop.clone(),
                        tag: *tag,
                    },
                });
                cur.y -= h + gap;
            }
            _ => {}
        }
    }
}

pub(super) fn paginate(
    flows: &[Flow],
    reserve: &BTreeMap<usize, f64>,
    note_page: &mut BTreeMap<u32, usize>,
    anchors: &mut BTreeMap<String, AnchorPos>,
) -> Vec<Page> {
    note_page.clear();
    anchors.clear();
    let mut pages: Vec<Page> = Vec::new();
    for flow in flows {
        let mut table_header: Vec<El> = Vec::new();
        let mut collecting_table_header = false;
        let mut in_table_body = false;
        if flow.new_page_before || pages.is_empty() {
            let mut pg = Page::new();
            pg.bg = flow.bg;
            pg.cover = flow.cover;
            pages.push(pg);
        }
        let geo = flow.geo;
        let top_first = flow.top.unwrap_or(geo.page_h - geo.mt);
        let start_page = pages.len() - 1;
        let mut cur = Cursor {
            page: start_page,
            col: 0,
            y: top_first,
        };
        let mut spanning_columns = false;
        let mut span_columns: Option<(usize, usize)> = None;
        let mut column_floor = BTreeMap::<(usize, usize), f64>::new();
        let page_top_of = |cur_page: usize| -> f64 {
            if cur_page == start_page {
                top_first
            } else {
                geo.page_h - geo.mt
            }
        };

        for (el_index, el) in flow.els.iter().enumerate() {
            match el {
                El::KeepWithNextLines(line_count) => {
                    let mut content_lines_seen = 0u8;
                    let mut keep_height = 0.0;
                    let mut scan = el_index + 1;
                    while scan < flow.els.len() && content_lines_seen < *line_count {
                        if matches!(flow.els[scan], El::KeepTogetherStart) {
                            let mut depth = 1usize;
                            let mut end = scan + 1;
                            while end < flow.els.len() && depth > 0 {
                                match flow.els[end] {
                                    El::KeepTogetherStart => depth += 1,
                                    El::KeepTogetherEnd => depth -= 1,
                                    _ => {}
                                }
                                end += 1;
                            }
                            let group_end = end.saturating_sub(1);
                            if depth == 0 {
                                for grouped in &flow.els[scan + 1..group_end] {
                                    match grouped {
                                        El::Line { h, gap, tag, .. } => {
                                            keep_height += h + gap;
                                            if !matches!(tag, Tag::H(_)) {
                                                content_lines_seen =
                                                    content_lines_seen.saturating_add(1);
                                            }
                                        }
                                        El::Math { m, gap } => {
                                            keep_height += m.height + m.depth + gap
                                        }
                                        El::Img { h, gap, .. } => keep_height += h + gap,
                                        El::Rule { h, gap, .. } => keep_height += h + gap,
                                        El::VSpace(height) => keep_height += height,
                                        _ => {}
                                    }
                                }
                                scan = end;
                                continue;
                            }
                        }
                        match &flow.els[scan] {
                            El::Line { h, gap, tag, .. } => {
                                keep_height += h + gap;
                                if !matches!(tag, Tag::H(_)) {
                                    content_lines_seen = content_lines_seen.saturating_add(1);
                                }
                            }
                            El::Math { m, gap } => keep_height += m.height + m.depth + gap,
                            El::Img { h, gap, .. } => keep_height += h + gap,
                            El::Rule { h, gap, .. } => keep_height += h + gap,
                            El::VSpace(height) => keep_height += height,
                            _ => {}
                        }
                        scan += 1;
                    }
                    let bottom = geo.mb + reserve.get(&cur.page).copied().unwrap_or(0.0);
                    let full_column_height = (geo.page_h - geo.mt - geo.mb).max(0.0);
                    if content_lines_seen >= *line_count
                        && keep_height <= full_column_height
                        && cur.y - keep_height < bottom
                    {
                        if !spanning_columns && cur.col + 1 < geo.columns {
                            cur.col += 1;
                            cur.y = column_floor
                                .get(&(cur.page, cur.col))
                                .copied()
                                .unwrap_or_else(|| page_top_of(cur.page));
                        } else {
                            let mut pg = Page::new();
                            pg.bg = flow.bg;
                            pg.cover = flow.cover;
                            pages.push(pg);
                            cur.page = pages.len() - 1;
                            cur.col = span_columns.map_or(0, |(first, _)| first);
                            cur.y = page_top_of(cur.page);
                        }
                    }
                }
                El::KeepTogetherStart => {
                    let mut depth = 1usize;
                    let mut end_index = None;
                    for (offset, next) in flow.els[el_index + 1..].iter().enumerate() {
                        match next {
                            El::KeepTogetherStart => depth += 1,
                            El::KeepTogetherEnd => {
                                depth -= 1;
                                if depth == 0 {
                                    end_index = Some(el_index + 1 + offset);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    if let Some(end_index) = end_index {
                        let block_height = flow.els[el_index + 1..end_index]
                            .iter()
                            .map(|item| match item {
                                El::Line { h, gap, .. } => h + gap,
                                El::Math { m, gap } => m.height + m.depth + gap,
                                El::Img { h, gap, .. } => h + gap,
                                El::Rule { h, gap, .. } => h + gap,
                                El::VSpace(v) => *v,
                                _ => 0.0,
                            })
                            .sum::<f64>();
                        let bottom = geo.mb + reserve.get(&cur.page).copied().unwrap_or(0.0);
                        let full_page_height = (geo.page_h - geo.mt - geo.mb).max(0.0);
                        if block_height <= full_page_height && cur.y - block_height < bottom {
                            let previous_position = (cur.page, cur.col);
                            if !spanning_columns && cur.col + 1 < geo.columns {
                                cur.col += 1;
                                cur.y = column_floor
                                    .get(&(cur.page, cur.col))
                                    .copied()
                                    .unwrap_or_else(|| page_top_of(cur.page));
                            } else {
                                let mut pg = Page::new();
                                pg.bg = flow.bg;
                                pg.cover = flow.cover;
                                pages.push(pg);
                                cur.page = pages.len() - 1;
                                cur.col = span_columns.map_or(0, |(first, _)| first);
                                cur.y = page_top_of(cur.page);
                            }
                            if in_table_body && (cur.page, cur.col) != previous_position {
                                replay_table_header(&table_header, &mut pages, &mut cur, geo);
                            }
                        }
                    }
                    continue;
                }
                El::ColumnStart(column) => {
                    let target = usize::from(*column).saturating_sub(1);
                    match target.cmp(&cur.col) {
                        std::cmp::Ordering::Less => {
                            let mut pg = Page::new();
                            pg.bg = flow.bg;
                            pg.cover = flow.cover;
                            pages.push(pg);
                            cur.page = pages.len() - 1;
                            cur.col = target;
                            cur.y = page_top_of(cur.page);
                        }
                        std::cmp::Ordering::Greater => {
                            cur.col = target;
                            cur.y = column_floor
                                .get(&(cur.page, target))
                                .copied()
                                .unwrap_or_else(|| page_top_of(cur.page));
                        }
                        std::cmp::Ordering::Equal => {}
                    }
                    continue;
                }
                El::ColumnSpanStart => {
                    if cur.col > 0 {
                        let mut pg = Page::new();
                        pg.bg = flow.bg;
                        pg.cover = flow.cover;
                        pages.push(pg);
                        cur.page = pages.len() - 1;
                        cur.col = 0;
                        cur.y = page_top_of(cur.page);
                    }
                    let last = geo.columns.saturating_sub(1);
                    span_columns = Some((0, last));
                    spanning_columns = geo.columns > 1;
                    continue;
                }
                El::ColumnSpanRangeStart { column, span } => {
                    let first = usize::from(*column).saturating_sub(1);
                    match first.cmp(&cur.col) {
                        std::cmp::Ordering::Less => {
                            let mut pg = Page::new();
                            pg.bg = flow.bg;
                            pg.cover = flow.cover;
                            pages.push(pg);
                            cur.page = pages.len() - 1;
                            cur.col = first;
                            cur.y = page_top_of(cur.page);
                        }
                        std::cmp::Ordering::Greater => {
                            cur.col = first;
                            cur.y = column_floor
                                .get(&(cur.page, first))
                                .copied()
                                .unwrap_or_else(|| page_top_of(cur.page));
                        }
                        std::cmp::Ordering::Equal => {}
                    }
                    let last = first
                        .saturating_add(usize::from(*span).max(1))
                        .min(geo.columns)
                        .saturating_sub(1);
                    span_columns = Some((first, last));
                    spanning_columns = last > first;
                    continue;
                }
                El::ColumnSpanEnd => {
                    spanning_columns = false;
                    let (first, last) = span_columns
                        .take()
                        .unwrap_or((0, geo.columns.saturating_sub(1)));
                    for column in first..=last {
                        column_floor.insert((cur.page, column), cur.y);
                    }
                    cur.col = first;
                    continue;
                }
                El::TableHeaderStart => {
                    table_header.clear();
                    collecting_table_header = true;
                    in_table_body = false;
                    continue;
                }
                El::TableBodyStart => {
                    collecting_table_header = false;
                    in_table_body = true;
                    continue;
                }
                El::TableEnd => {
                    collecting_table_header = false;
                    in_table_body = false;
                    table_header.clear();
                    continue;
                }
                _ => {}
            }
            if collecting_table_header {
                table_header.push(el.clone());
            }
            if matches!(el, El::PageBreak) {
                let at_top = cur.y == page_top_of(cur.page);
                if !at_top {
                    let mut pg = Page::new();
                    pg.bg = flow.bg;
                    pg.cover = flow.cover;
                    pages.push(pg);
                    cur.page = pages.len() - 1;
                    cur.col = 0;
                    cur.y = geo.page_h - geo.mt;
                }
                continue;
            }
            // altura necesaria
            let (need, gap) = match el {
                El::Line { h, gap, .. } => (*h, *gap),
                El::Math { m, gap } => (m.height + m.depth, *gap),
                El::Img { h, gap, .. } => (*h, *gap),
                El::Rule { h, gap, .. } => (*h, *gap),
                El::VSpace(v) => (*v, 0.0),
                El::KeepTogetherStart | El::KeepTogetherEnd | El::KeepWithNextLines(_) => {
                    (0.0, 0.0)
                }
                El::PageBreak
                | El::TableHeaderStart
                | El::TableBodyStart
                | El::TableEnd
                | El::ColumnStart(_)
                | El::ColumnSpanStart
                | El::ColumnSpanRangeStart { .. }
                | El::ColumnSpanEnd
                | El::Anchor { .. } => (0.0, 0.0),
            };
            let page_reserve = |p_idx: usize| reserve.get(&p_idx).copied().unwrap_or(0.0);
            let bottom = geo.mb + page_reserve(cur.page);
            // salto de columna / página si no cabe
            let h_total = need + gap;
            let previous_position = (cur.page, cur.col);
            if cur.y - h_total < bottom {
                // ¿cabe en la columna siguiente?
                if !spanning_columns && cur.col + 1 < geo.columns {
                    cur.col += 1;
                    cur.y = column_floor
                        .get(&(cur.page, cur.col))
                        .copied()
                        .unwrap_or_else(|| page_top_of(cur.page));
                } else {
                    // nueva página
                    let mut pg = Page::new();
                    pg.bg = flow.bg;
                    pg.cover = flow.cover;
                    pages.push(pg);
                    cur.page = pages.len() - 1;
                    cur.col = span_columns.map_or(0, |(first, _)| first);
                    cur.y = page_top_of(cur.page);
                }
            }
            if in_table_body && (cur.page, cur.col) != previous_position {
                replay_table_header(&table_header, &mut pages, &mut cur, geo);
            }
            let colx = geo.col_x(cur.col);
            // si tras saltar sigue sin caber (elemento enorme), se coloca igual
            match el {
                El::Anchor { key } => {
                    // el ancla apunta a la posición actual (página + columna + y)
                    anchors.insert(
                        key.clone(),
                        AnchorPos {
                            page: cur.page,
                            col: cur.col,
                            y: cur.y,
                        },
                    );
                }
                El::VSpace(v) => {
                    cur.y -= v;
                }
                El::PageBreak
                | El::TableHeaderStart
                | El::TableBodyStart
                | El::TableEnd
                | El::ColumnStart(_)
                | El::ColumnSpanStart
                | El::ColumnSpanRangeStart { .. }
                | El::ColumnSpanEnd
                | El::KeepTogetherStart
                | El::KeepTogetherEnd
                | El::KeepWithNextLines(_) => {}
                El::Rule { x, w, h, color, .. } => {
                    pages[cur.page].placed.push(Placed {
                        x: colx + x,
                        y: cur.y - h,
                        kind: PK::Rect {
                            w: *w,
                            h: *h,
                            color: *color,
                        },
                    });
                    cur.y -= h + gap;
                }
                El::Line {
                    spans,
                    h,
                    size,
                    tracking_pt,
                    gap,
                    color,
                    background,
                    drop,
                    tag,
                } => {
                    // anotar notas de esta línea en la página
                    for (_, seg) in spans {
                        if let Seg::Note { n, .. } = seg {
                            note_page.insert(*n, cur.page);
                        }
                    }
                    if let Some((background, pad_y)) = background {
                        pages[cur.page].placed.push(Placed {
                            x: colx,
                            y: cur.y - h - pad_y,
                            kind: PK::Rect {
                                w: geo.col_w(),
                                h: h + 2.0 * pad_y,
                                color: *background,
                            },
                        });
                    }
                    let baseline = cur.y - size * 0.86;
                    pages[cur.page].placed.push(Placed {
                        x: colx,
                        y: baseline,
                        kind: PK::Line {
                            spans: spans.clone(),
                            size: *size,
                            tracking_pt: *tracking_pt,
                            color: *color,
                            drop: drop.clone(),
                            tag: *tag,
                        },
                    });
                    cur.y -= h + gap;
                }
                El::Math { m, gap } => {
                    let baseline = cur.y - m.height;
                    pages[cur.page].placed.push(Placed {
                        x: colx + m.x,
                        y: baseline,
                        kind: PK::Math(m.clone()),
                    });
                    cur.y -= m.height + m.depth + gap;
                }
                El::Img { idx, x, w, h, gap } => {
                    pages[cur.page].placed.push(Placed {
                        x: colx + x,
                        y: cur.y,
                        kind: PK::Img {
                            idx: *idx,
                            w: *w,
                            h: *h,
                        },
                    });
                    cur.y -= h + gap;
                }
            }
        }
    }
    pages
}
