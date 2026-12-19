use crate::{app::App, backend::Filter, draw::*, pb::ClipRecord, view::*};
use std::time::{SystemTime, UNIX_EPOCH};

const LIGHT: u32 = 0xa0a0a8;
const LINE: u32 = 0xeaeaec;
const KEY: u32 = 0xededee;
const TABS: [&str; 6] = ["全部", "文本", "链接", "图片", "文件", "收藏"];
pub fn glyph(r: &ClipRecord) -> char {
    match r.kind {
        _ if r.is_link => '\u{e71b}',
        3 => '\u{eb9f}',
        4 if r.items.first().is_some_and(|i| i.is_dir) => '\u{e8b7}',
        4 => '\u{e7c3}',
        _ => '\u{e8a5}',
    }
}
pub fn label(r: &ClipRecord) -> String {
    if !r.alias.is_empty() {
        return r.alias.clone();
    }
    if !r.text_preview.is_empty() {
        return brief(r.text_preview.trim(), 150);
    }
    if r.kind == 3 {
        return format!("图片    {}", bytes(r.total_size));
    }
    match r.items.first() {
        Some(first) if r.items.len() > 1 => format!("{} 等 {} 项", first.name, r.items.len()),
        Some(first) => first.name.clone(),
        None => "文件".into(),
    }
}
pub fn empty(app: &App) -> &'static str {
    if !app.online {
        "正在连接隔空贴…"
    } else if app.searching {
        ""
    } else if !app.query.is_empty() {
        "没有匹配的记录"
    } else if app.filter == Filter::Favorites {
        "暂无收藏"
    } else {
        "暂无记录"
    }
}
fn age(seconds: i64) -> String {
    match seconds {
        ..60 => "刚刚".into(),
        60..3600 => format!("{} 分钟前", seconds / 60),
        3600..86400 => format!("{} 小时前", seconds / 3600),
        86400..2592000 => format!("{} 天前", seconds / 86400),
        2592000..31536000 => format!("{} 个月前", seconds / 2592000),
        _ => format!("{} 年前", seconds / 31536000),
    }
}
pub fn stamp(r: &ClipRecord) -> String {
    let t = if r.favorite && r.favorited_at_unix > 0 {
        r.favorited_at_unix
    } else {
        r.created_at_unix
    };
    match r.status {
        2 => "点击获取".into(),
        3 => "获取中".into(),
        4 => "重新获取".into(),
        5 => "已过期".into(),
        _ if t <= 0 => String::new(),
        _ => age((SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64)
            .saturating_sub(t)),
    }
}
fn footer(f: &mut Screen, app: &App) {
    if !app.note.is_empty() {
        f.text(Area(14, 430, 530, 29), &app.note, 12, MUTED);
        return;
    }
    let mut x = 13;
    for (keys, title) in [
        (
            "↵",
            if app.cfg.quick_paste_copy_only {
                "复制"
            } else {
                "粘贴"
            },
        ),
        ("Shift ↵", "纯文本"),
        ("Ctrl ↵", "仅复制"),
        ("Ctrl D", "收藏"),
        ("Alt P", "预览"),
        ("Esc", "关闭"),
    ] {
        for key in keys.split_whitespace() {
            let w = match key {
                "Shift" => 34,
                "Ctrl" => 29,
                "Alt" | "Esc" => 24,
                "↵" => 19,
                _ => 17,
            };
            let a = Area(x, 436, w, 16);
            f.fill(a, 4, KEY);
            if key == "↵" {
                f.icon(a, '\u{e751}', 10, MUTED);
            } else {
                f.center(a, key, 11, MUTED);
            }
            x += w + 2;
        }
        x += 2;
        let w = title.chars().count() as i32 * 12 + 2;
        f.text(Area(x, 430, w, 29), title, 12, MUTED);
        x += w + 12;
    }
}
fn detail(f: &mut Screen, app: &App) {
    f.fill(Area(559, 1, 1, 458), 0, LINE);
    let Some(r) = app.rows.get(app.selected) else {
        return;
    };
    let source = if !r.via_name.is_empty() {
        &r.via_name
    } else if r.outgoing {
        "本机"
    } else {
        &r.origin_device_name
    };
    f.text(Area(578, 7, 220, 35), brief(source, 28), 13, MUTED);
    f.right(Area(790, 7, 110, 35), bytes(r.total_size), 12, MUTED);
    f.fill(Area(578, 47, 324, 1), 0, LINE);
    let area = Area(578, 62, 324, 366);
    if !app.preview_id.is_empty() {
        match app.image_path.as_deref() {
            Some("") => f.center(area, "图片暂不可用", 13, MUTED),
            None => f.center(area, "正在载入…", 13, MUTED),
            Some(path) => f.image(area, path),
        }
    } else if r.kind == 4 {
        for (i, item) in r.items.iter().take(12).enumerate() {
            let y = 57 + i as i32 * 30;
            f.text(Area(578, y, 242, 30), brief(&item.name, 32), 13, INK);
            f.right(
                Area(824, y, 76, 30),
                if item.is_dir {
                    "文件夹".into()
                } else {
                    bytes(item.size)
                },
                12,
                MUTED,
            );
        }
        f.text(
            Area(578, 423, 310, 29),
            format!("共 {} 项", r.items.len()),
            12,
            MUTED,
        );
    } else {
        f.wrap(area, &r.text_preview, 14, INK);
    }
}
impl View {
    pub fn picker(&mut self, app: &App) {
        let f = &mut self.screen;
        let width = if app.preview { 920 } else { 560 };
        f.fill(Area(0, 0, width, 460), 8, 0xbfbfbf);
        f.fill(Area(1, 1, width - 2, 458), 7, WHITE);
        f.icon(Area(10, 11, 22, 25), '\u{e721}', 13, LIGHT);
        self.hits.push((Area(3, 2, 514, 43), Action::Focus));
        let pane = Area(523, 6, 36, 36);
        f.icon(
            pane,
            if app.preview { '\u{e89f}' } else { '\u{e8a0}' },
            14,
            if app.preview { BRAND } else { LIGHT },
        );
        self.hits.push((pane, Action::Preview));
        for (i, tab) in Filter::TABS.iter().zip(TABS).enumerate() {
            let (kind, title) = tab;
            let a = Area(11 + i as i32 * 45, 50, 41, 22);
            let active = app.filter == *kind;
            if active {
                f.fill(a, 6, KEY);
            }
            f.center(
                a,
                title,
                if active { -13 } else { 13 },
                if active { INK } else { MUTED },
            );
            self.hits
                .push((Area(a.0 - 1, 46, 44, 29), Action::FilterBy(*kind)));
        }
        f.fill(Area(1, 76, 558, 1), 0, LINE);
        if app.rows.is_empty() {
            f.center(Area(10, 195, 540, 82), empty(app), 13, LIGHT);
        }
        for (i, r) in app.rows.iter().enumerate().skip(app.offset).take(9) {
            let y = 81 + 36 * (i - app.offset) as i32;
            let a = Area(5, y, 550, 36);
            let active = i == app.selected;
            if active {
                f.fill(a, 6, BRAND);
            } else if app.hover == Some(i) {
                f.fill(a, 6, 0xf4f4f5);
            }
            let fg = if active { WHITE } else { INK };
            let dim = if active { 0xe0edff } else { LIGHT };
            if i < 9 {
                let modifier = if app.cfg.quick_paste_index_modifier == "ctrl" {
                    "Ctrl"
                } else {
                    "Alt"
                };
                f.text(
                    Area(14, y, 42, 36),
                    format!("{modifier}+{}", i + 1),
                    -12,
                    if active { WHITE } else { LIGHT },
                );
            }
            f.icon(
                Area(54, y, 21, 36),
                glyph(r),
                13,
                if active { WHITE } else { MUTED },
            );
            let star = r.favorite || r.favorited;
            let origin = if !r.via_name.is_empty() {
                &r.via_name
            } else if !r.outgoing {
                &r.origin_device_name
            } else {
                ""
            };
            let right = if origin.is_empty() { 466 } else { 379 };
            f.text(
                Area(83, y, right - 83, 36),
                brief(&label(r), if origin.is_empty() { 52 } else { 40 }),
                13,
                fg,
            );
            if !origin.is_empty() {
                f.right(Area(382, y, 82, 36), brief(origin, 12), 11, dim);
            }
            if star {
                f.icon(
                    Area(465, y, 14, 36),
                    '\u{e735}',
                    10,
                    if active { WHITE } else { BRAND },
                );
            }
            f.right(
                Area(480, y, 67, 36),
                stamp(r),
                12,
                if active { 0xe0edff } else { MUTED },
            );
            self.hits.push((a, Action::Use(i)));
        }
        if app.rows.len() > 9 {
            let h = (324 * 9 / app.rows.len()).max(14) as i32;
            let y = 81 + (324 - h) * app.offset as i32 / (app.rows.len() - 9) as i32;
            f.fill(Area(556, y, 2, h), 1, 0xc9c9cd);
        }
        f.fill(Area(1, 429, 558, 1), 0, LINE);
        footer(f, app);
        if app.preview {
            detail(f, app);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn age_boundaries() {
        for (s, label) in [
            (-1, "刚刚"),
            (59, "刚刚"),
            (60, "1 分钟前"),
            (1500, "25 分钟前"),
            (3600, "1 小时前"),
            (86400, "1 天前"),
        ] {
            assert_eq!(age(s), label)
        }
    }
    #[test]
    fn single_line() {
        let mut r = ClipRecord {
            text_preview: "one\ntwo".into(),
            ..Default::default()
        };
        assert_eq!(label(&r), "one two");
        r.alias = "名字".into();
        assert_eq!(label(&r), "名字");
    }
}
