//! BALKU のカード絵（原本: BalkuClient.tsx の MatIcon / MatFace / ProjectArt）。
//!
//! 外部アセットではなくコードで組み立てるフラット SVG。原本の JSX を
//! HTML 文字列として 1:1 に写したもの（色・座標は原本の数値そのまま）。

/// 素材種 → 面のクラス接尾辞（原本 KIND_FACE）。
fn kind_face(kind: &str) -> &'static str {
    match kind {
        "木材" => "wood",
        "鉄骨" => "steel",
        "コンクリート" => "concrete",
        "ガラス" => "glass",
        "銅線" => "copper",
        "合金" => "alloy",
        "超伝導体" => "super",
        _ => "trash",
    }
}

/// 素材の描き分けアイコン（原本 MatIcon）。
pub fn mat_icon_html(kind: &str) -> String {
    let body = match kind {
        "木材" => {
            r###"<rect x="2.5" y="6.5" width="19" height="6" rx="3" /><circle cx="17.8" cy="9.5" r="1.5" /><path d="M5 16.5h13M8.5 19.5h10" /><rect x="4" y="14.5" width="16" height="5" rx="2.5" />"###
        }
        "鉄骨" => {
            r###"<path d="M5 4.5h14M5 19.5h14M12 4.5v15" /><path d="M8.5 4.5v15M15.5 4.5v15" stroke-width="0.9" opacity="0.55" />"###
        }
        "コンクリート" => {
            r###"<rect x="3.5" y="5.5" width="17" height="13" rx="1.5" /><circle cx="8" cy="10" r="0.4" fill="currentColor" /><circle cx="15.5" cy="9" r="0.4" fill="currentColor" /><circle cx="11" cy="14.5" r="0.4" fill="currentColor" /><circle cx="17.5" cy="14" r="0.4" fill="currentColor" />"###
        }
        "ガラス" => {
            r###"<rect x="4.5" y="3.5" width="15" height="17" rx="1.5" /><path d="M8 17.5 16.5 6.5M11 19l6.5-8.5" stroke-width="1.1" opacity="0.7" />"###
        }
        "銅線" => {
            r###"<circle cx="12" cy="12" r="8" /><circle cx="12" cy="12" r="4.8" /><circle cx="12" cy="12" r="1.6" />"###
        }
        "合金" => {
            r###"<path d="M6 15.5 8.8 8h6.4L18 15.5z" /><path d="M4.5 19h15M9.8 11.5h4.4" />"###
        }
        "超伝導体" => {
            r###"<circle cx="12" cy="12" r="8.2" stroke-dasharray="3.5 2.6" /><path d="M12.8 6.5 9 13h2.6l-1.2 4.8L14.5 11h-2.7z" fill="currentColor" stroke="none" />"###
        }
        _ => {
            r###"<path d="M8 5.5 12 3.8l3.4 1.4 4 2.2.6 4.2-1.8 4-3.8 3-4.6-.4-3.6-2.8L4.6 11 5.8 7.2z" /><path d="M8.5 6.5 11 11l4.5-3M11 11l1 6M11 11l5.5 2.5" stroke-width="1.1" opacity="0.7" />"###
        }
    };
    format!(
        r###"<svg viewBox="0 0 24 24" class="balku-mat-icon" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{body}</svg>"###
    )
}

/// 素材カードの面（原本 MatFace）。
pub fn mat_face_html(kind: &str, premium: bool, mini: bool) -> String {
    format!(
        r###"<span class="balku-matface balku-matface-{}{}">{}{}</span>"###,
        kind_face(kind),
        if mini { " balku-matface-mini" } else { "" },
        mat_icon_html(kind),
        {
            let mut s = format!("<span>{kind}</span>");
            if premium {
                s.push_str(r###"<span class="balku-mat-rare">レア</span>"###);
            }
            s
        }
    )
}

/// 企画名 → モチーフ（原本 PROJECT_ART）。
fn project_motif(name: &str) -> Option<&'static str> {
    Some(match name {
        "ミステリーハウス" => "mystery",
        "小屋" => "house",
        "光ファイバー" => "network",
        "ミュージアム" => "museum",
        "ゴミ山" => "trash",
        "解体工事" => "wrench",
        "環境アセス" => "leaf",
        "地下シェルター" => "shelter",
        "スマート農場" => "farm",
        "風力発電所" => "wind",
        "水族館" => "aqua",
        "宇宙港" => "rocket",
        "緊急補修" => "wrench",
        "独占契約" => "scroll",
        "高層ビル" => "tower",
        "原子力施設" => "nuclear",
        "遊園地" => "wheel",
        "整地" => "ground",
        "資材調達" => "crate",
        "コストカット" => "chart",
        "文句" => "speech",
        "産業スパイ" => "eye",
        "内部工作" => "gear",
        "木材調達" => "logs",
        "鉄骨調達" => "beam",
        "コンクリ調達" => "blocks",
        "ガラス調達" => "pane",
        "銅線調達" => "coil",
        "ホール" => "hall",
        "住宅街" => "houses",
        "再開発" => "crane",
        "巨大温室" => "greenhouse",
        "つり橋" => "bridge",
        "オフィス" => "office",
        "ガラスドーム" => "dome",
        "言いがかり" => "speech",
        "品質保証" => "badge",
        "文句を言うもんく" => "speech",
        "施工停止命令" => "sign",
        "通信制御棟" => "antenna",
        "高耐久ドーム" => "dome",
        "都市物流港" => "port",
        "深層研究区" => "lab",
        "量子通信塔" => "antenna",
        "浮体都市中枢" => "float",
        "電力供給網" => "power",
        _ => return None,
    })
}

/// 効果タイプ → モチーフ（原本 EFFECT_ART）。
fn effect_motif(effect_type: &str) -> Option<&'static str> {
    Some(match effect_type {
        "coins" => "crate",
        "draw" => "scroll",
        "pointBoost" => "tower",
        "stealCoins" => "speech",
        "stealCard" => "eye",
        "discard" => "wrench",
        "gainMaterial" => "crate",
        "randomMaterial" => "crate",
        "randomProject" => "scroll",
        "income" => "power",
        "forceBulk" => "sign",
        "mysteryHouse" => "mystery",
        _ => return None,
    })
}

/// モチーフ → [主色, アクセント色]（原本 ART_COLORS）。
fn art_colors(motif: &str) -> (&'static str, &'static str) {
    match motif {
        "house" => ("#c96f4a", "#7a3b2e"),
        "houses" => ("#b85c48", "#5d7a4e"),
        "tower" => ("#4a6b8a", "#2c4356"),
        "office" => ("#5d7d99", "#33566b"),
        "bridge" => ("#8a4f3d", "#d9a05a"),
        "dome" => ("#7fb3c8", "#3e7ca6"),
        "greenhouse" => ("#8fd0a8", "#3f8f5f"),
        "museum" => ("#d9c9a3", "#8a6d3b"),
        "hall" => ("#a3703f", "#5f3d22"),
        "farm" => ("#7ba05b", "#c94f43"),
        "wind" => ("#9db8c4", "#39bfe8"),
        "nuclear" => ("#b9c0c7", "#e0a100"),
        "power" => ("#f5c518", "#33566b"),
        "antenna" => ("#6d7f8c", "#39bfe8"),
        "rocket" => ("#e8e4da", "#c94f43"),
        "port" => ("#4a7d99", "#d9a05a"),
        "aqua" => ("#3e7ca6", "#7fd4e8"),
        "wheel" => ("#c95d7a", "#f5c518"),
        "lab" => ("#7a6fb0", "#57c785"),
        "shelter" => ("#6b6f66", "#3d4038"),
        "mystery" => ("#3a3f5c", "#8a7fd4"),
        "trash" => ("#8a7a5c", "#5d5240"),
        "crane" => ("#d9a05a", "#33566b"),
        "wrench" => ("#8c99a3", "#4a5a66"),
        "scroll" => ("#e8dcc0", "#a3854f"),
        "speech" => ("#e8e4da", "#c94f43"),
        "eye" => ("#e8e4da", "#33566b"),
        "gear" => ("#8c99a3", "#33566b"),
        "leaf" => ("#57c785", "#2c7a4b"),
        "logs" => ("#a3703f", "#6e4a26"),
        "beam" => ("#7d99ae", "#42657c"),
        "blocks" => ("#b9bcbe", "#7d8287"),
        "pane" => ("#a8d4e6", "#5b93ad"),
        "coil" => ("#c97b4a", "#8a4f26"),
        "crate" => ("#b3854f", "#7a5a30"),
        "ground" => ("#a38f6e", "#57c785"),
        "chart" => ("#5d7d99", "#c94f43"),
        "badge" => ("#f5c518", "#2c7a4b"),
        "sign" => ("#e36a61", "#e8e4da"),
        "network" => ("#33566b", "#39bfe8"),
        "float" => ("#4a7d99", "#f5c518"),
        _ => ("#5d7d99", "#33566b"),
    }
}

const GROUND: &str = r###"<rect x="0" y="30" width="48" height="6" fill="#00000022" />"###;

fn win(x: i32, y: i32) -> String {
    format!(r###"<rect x="{x}" y="{y}" width="3" height="4" fill="#ffe9a8" />"###)
}

/// モチーフの図形群（原本 artShapes）。
fn art_shapes(motif: &str, m: &str, a: &str) -> String {
    let g = GROUND;
    match motif {
        "house" => format!(
            r###"{g}<polygon points="10,15 24,5 38,15" fill="{a}" /><rect x="14" y="15" width="20" height="15" fill="{m}" /><rect x="21" y="21" width="6" height="9" fill="{a}" />{}{}"###,
            win(16, 18),
            win(29, 18)
        ),
        "houses" => format!(
            r###"{g}<polygon points="2,18 12,10 22,18" fill="{a}" /><rect x="5" y="18" width="14" height="12" fill="{m}" /><polygon points="24,16 36,7 48,16" fill="{a}" /><rect x="27" y="16" width="17" height="14" fill="{m}" /><rect x="33" y="22" width="5" height="8" fill="{a}" />"###
        ),
        "tower" => {
            let mut s = format!(
                r###"{g}<rect x="18" y="3" width="12" height="27" fill="{m}" /><rect x="16" y="1" width="16" height="3" fill="{a}" />"###
            );
            for y in [7, 13, 19] {
                s.push_str(&win(21, y));
                s.push_str(&win(26, y));
            }
            s
        }
        "office" => {
            let mut s = format!(r###"{g}<rect x="9" y="7" width="30" height="23" fill="{m}" />"###);
            for y in [11, 17, 23] {
                for x in [13, 20, 27, 34] {
                    s.push_str(&win(x, y));
                }
            }
            s
        }
        "bridge" => format!(
            r###"{g}<rect x="2" y="24" width="44" height="3" fill="{m}" /><rect x="10" y="10" width="4" height="14" fill="{a}" /><rect x="34" y="10" width="4" height="14" fill="{a}" /><path d="M2 24 Q 24 8 46 24" stroke="{a}" stroke-width="2" fill="none" /><path d="M12 17 L12 24 M24 13 L24 24 M36 17 L36 24" stroke="{a}" stroke-width="1.5" />"###
        ),
        "dome" => format!(
            r###"{g}<path d="M8 30 A 16 16 0 0 1 40 30 Z" fill="{m}" /><path d="M16 30 A 8 12 0 0 1 32 30" stroke="{a}" stroke-width="2" fill="none" /><rect x="22" y="10" width="4" height="5" fill="{a}" />"###
        ),
        "greenhouse" => format!(
            r###"{g}<path d="M6 30 A 18 18 0 0 1 42 30 Z" fill="{m}" opacity="0.75" /><path d="M15 30 A 9 14 0 0 1 33 30 M24 12 L24 30" stroke="{a}" stroke-width="1.6" fill="none" /><polygon points="20,30 24,22 28,30" fill="{a}" />"###
        ),
        "museum" => {
            let mut s = format!(r###"{g}<polygon points="24,4 44,13 4,13" fill="{a}" />"###);
            for x in [8, 17, 27, 36] {
                s.push_str(&format!(
                    r###"<rect x="{x}" y="16" width="4" height="12" fill="{m}" />"###
                ));
            }
            s.push_str(&format!(
                r###"<rect x="4" y="28" width="40" height="2" fill="{a}" />"###
            ));
            s
        }
        "hall" => format!(
            r###"{g}<path d="M10 30 L10 16 A 14 12 0 0 1 38 16 L38 30 Z" fill="{m}" /><path d="M20 30 L20 22 A 4 5 0 0 1 28 22 L28 30 Z" fill="{a}" />"###
        ),
        "farm" => format!(
            r###"{g}<circle cx="40" cy="7" r="4" fill="{a}" /><polygon points="8,16 20,8 32,16" fill="{a}" /><rect x="11" y="16" width="18" height="12" fill="{m}" /><path d="M2 30 L46 30 M4 33 L44 33" stroke="{a}" stroke-width="1.6" /><polygon points="34,28 37,20 40,28" fill="{a}" />"###
        ),
        "wind" => format!(
            r###"{g}<rect x="14" y="14" width="3" height="16" fill="{m}" /><polygon points="15.5,14 18,3 13.5,3" fill="{a}" /><polygon points="15.5,14 25,17 24,12" fill="{a}" /><polygon points="15.5,14 7,19 10,22" fill="{a}" /><rect x="30" y="20" width="12" height="10" fill="{m}" /><polygon points="28,20 36,14 44,20" fill="{a}" />"###
        ),
        "nuclear" => format!(
            r###"{g}<polygon points="16,30 19,10 29,10 32,30" fill="{m}" /><ellipse cx="24" cy="7" rx="7" ry="3" fill="{a}" opacity="0.8" /><ellipse cx="31" cy="4" rx="5" ry="2.4" fill="{a}" opacity="0.55" />"###
        ),
        "power" => format!(
            r###"{g}<polygon points="25,3 13,19 22,19 19,31 35,14 26,14" fill="{m}" stroke="{a}" stroke-width="1.4" />"###
        ),
        "antenna" => format!(
            r###"{g}<polygon points="24,8 16,30 32,30" fill="none" stroke="{m}" stroke-width="2.4" /><path d="M14 12 A 13 13 0 0 1 34 12 M17 15 A 8 8 0 0 1 31 15" stroke="{a}" stroke-width="2" fill="none" /><circle cx="24" cy="9" r="2.4" fill="{a}" />"###
        ),
        "rocket" => format!(
            r###"{g}<polygon points="24,2 30,12 30,24 18,24 18,12" fill="{m}" /><polygon points="18,20 12,28 18,27 30,27 36,28 30,20" fill="{a}" /><circle cx="24" cy="14" r="3.4" fill="{a}" /><polygon points="21,28 24,35 27,28" fill="#f5c518" />"###
        ),
        "port" => format!(
            r###"{g}<rect x="6" y="6" width="3" height="20" fill="{m}" /><rect x="6" y="6" width="30" height="3" fill="{m}" /><line x1="30" y1="9" x2="30" y2="16" stroke="{a}" stroke-width="1.6" /><rect x="26" y="16" width="9" height="6" fill="{a}" /><rect x="8" y="22" width="11" height="6" fill="{a}" /><path d="M0 32 Q 6 29 12 32 T 24 32 T 36 32 T 48 32" stroke="{m}" stroke-width="2" fill="none" />"###
        ),
        "aqua" => format!(
            r###"{g}<path d="M0 10 Q 6 6 12 10 T 24 10 T 36 10 T 48 10" stroke="{m}" stroke-width="2.4" fill="none" /><ellipse cx="22" cy="22" rx="9" ry="5" fill="{a}" /><polygon points="30,22 37,17 37,27" fill="{a}" /><circle cx="18" cy="21" r="1.4" fill="#fff" /><circle cx="38" cy="14" r="1.8" fill="{m}" /><circle cx="42" cy="19" r="1.2" fill="{m}" />"###
        ),
        "wheel" => format!(
            r###"{g}<circle cx="24" cy="15" r="11" fill="none" stroke="{m}" stroke-width="2.4" /><path d="M24 4 L24 26 M13 15 L35 15 M16 7 L32 23 M32 7 L16 23" stroke="{a}" stroke-width="1.4" /><polygon points="24,26 17,32 31,32" fill="{a}" />"###
        ),
        "lab" => format!(
            r###"{g}<polygon points="20,6 28,6 28,14 36,27 36,30 12,30 12,27 20,14" fill="{m}" opacity="0.85" /><rect x="18" y="3" width="12" height="3" fill="{a}" /><circle cx="21" cy="24" r="2" fill="{a}" /><circle cx="27" cy="26" r="1.5" fill="{a}" /><rect x="14" y="27" width="20" height="3" fill="{a}" opacity="0.7" />"###
        ),
        "shelter" => format!(
            r###"<rect x="0" y="24" width="48" height="12" fill="{a}" opacity="0.5" /><path d="M8 24 A 16 12 0 0 1 40 24 Z" fill="{m}" /><rect x="20" y="17" width="8" height="7" fill="{a}" />"###
        ),
        "mystery" => format!(
            r###"{g}<circle cx="39" cy="7" r="4.4" fill="{a}" /><polygon points="8,16 22,7 36,16" fill="{a}" /><rect x="11" y="16" width="22" height="14" fill="{m}" /><rect x="19" y="21" width="6" height="9" fill="#171a2e" /><circle cx="15" cy="12" r="1.3" fill="#ffe9a8" /><circle cx="30" cy="10" r="1" fill="#ffe9a8" />"###
        ),
        "trash" => format!(
            r###"{g}<polygon points="6,30 16,16 26,24 33,14 44,30" fill="{m}" /><rect x="18" y="10" width="6" height="5" fill="{a}" transform="rotate(18 21 12)" /><circle cx="33" cy="12" r="2.6" fill="{a}" />"###
        ),
        "crane" => format!(
            r###"{g}<rect x="10" y="4" width="3.4" height="26" fill="{m}" /><rect x="10" y="4" width="34" height="3.4" fill="{m}" /><line x1="38" y1="7" x2="38" y2="15" stroke="{a}" stroke-width="1.6" /><rect x="33" y="15" width="10" height="7" fill="{a}" /><rect x="20" y="22" width="12" height="8" fill="{a}" opacity="0.65" />"###
        ),
        "wrench" => format!(
            r###"{g}<circle cx="17" cy="12" r="6" fill="none" stroke="{m}" stroke-width="4" /><rect x="21" y="15" width="5" height="16" fill="{m}" transform="rotate(-38 23 23)" /><circle cx="38" cy="10" r="2" fill="{a}" />"###
        ),
        "scroll" => format!(
            r###"{g}<rect x="10" y="10" width="28" height="16" fill="{m}" /><circle cx="10" cy="18" r="5" fill="{a}" /><circle cx="38" cy="18" r="5" fill="{a}" /><path d="M16 16 L32 16 M16 21 L29 21" stroke="{a}" stroke-width="1.8" />"###
        ),
        "speech" => format!(
            r###"{g}<rect x="7" y="7" width="34" height="17" rx="5" fill="{m}" /><polygon points="16,24 14,31 24,24" fill="{m}" /><circle cx="17" cy="15" r="2" fill="{a}" /><circle cx="24" cy="15" r="2" fill="{a}" /><circle cx="31" cy="15" r="2" fill="{a}" />"###
        ),
        "eye" => format!(
            r###"{g}<ellipse cx="24" cy="17" rx="17" ry="9" fill="{m}" /><circle cx="24" cy="17" r="5.4" fill="{a}" /><circle cx="24" cy="17" r="2.2" fill="#171a2e" />"###
        ),
        "gear" => {
            let mut s = format!(
                r###"{g}<circle cx="24" cy="17" r="9" fill="{m}" /><circle cx="24" cy="17" r="3.6" fill="#dceef5" />"###
            );
            for deg in [0, 45, 90, 135, 180, 225, 270, 315] {
                s.push_str(&format!(r###"<rect x="22.4" y="4" width="3.2" height="6" fill="{a}" transform="rotate({deg} 24 17)" />"###));
            }
            s
        }
        "leaf" => format!(
            r###"{g}<path d="M10 28 C 8 12 20 5 38 6 C 37 24 26 31 10 28 Z" fill="{m}" /><path d="M12 27 C 20 19 28 12 36 8" stroke="{a}" stroke-width="1.8" fill="none" />"###
        ),
        "logs" => format!(
            r###"{g}<rect x="6" y="10" width="30" height="7" rx="3.5" fill="{m}" /><rect x="10" y="19" width="30" height="7" rx="3.5" fill="{m}" /><circle cx="36" cy="13.5" r="3.4" fill="{a}" /><circle cx="40" cy="22.5" r="3.4" fill="{a}" />"###
        ),
        "beam" => format!(
            r###"{g}<rect x="8" y="9" width="32" height="4.6" fill="{m}" /><rect x="8" y="23" width="32" height="4.6" fill="{m}" /><rect x="21" y="13" width="6" height="10" fill="{a}" />"###
        ),
        "blocks" => format!(
            r###"{g}<rect x="8" y="21" width="15" height="8" fill="{m}" /><rect x="25" y="21" width="15" height="8" fill="{a}" opacity="0.75" /><rect x="16" y="12" width="15" height="8" fill="{m}" opacity="0.85" />"###
        ),
        "pane" => format!(
            r###"{g}<rect x="12" y="6" width="24" height="24" fill="{m}" opacity="0.8" /><path d="M17 26 L29 10 M23 28 L33 14" stroke="{a}" stroke-width="2.4" />"###
        ),
        "coil" => format!(
            r###"{g}<ellipse cx="24" cy="11" rx="12" ry="4.6" fill="none" stroke="{m}" stroke-width="3" /><ellipse cx="24" cy="18" rx="12" ry="4.6" fill="none" stroke="{a}" stroke-width="3" /><ellipse cx="24" cy="25" rx="12" ry="4.6" fill="none" stroke="{m}" stroke-width="3" />"###
        ),
        "crate" => format!(
            r###"{g}<rect x="11" y="9" width="26" height="21" fill="{m}" /><path d="M11 9 L37 30 M37 9 L11 30" stroke="{a}" stroke-width="2.2" />"###
        ),
        "ground" => format!(
            r###"{g}<rect x="4" y="27" width="40" height="3.4" fill="{m}" /><path d="M6 23 L42 23" stroke="{a}" stroke-width="1.6" stroke-dasharray="4 3" /><rect x="35" y="10" width="2" height="13" fill="{a}" /><polygon points="37,10 44,12.4 37,15" fill="#c94f43" />"###
        ),
        "chart" => format!(
            r###"{g}<rect x="9" y="10" width="6" height="17" fill="{m}" /><rect x="19" y="15" width="6" height="12" fill="{m}" opacity="0.8" /><rect x="29" y="20" width="6" height="7" fill="{m}" opacity="0.6" /><path d="M8 8 L40 22" stroke="{a}" stroke-width="2.2" /><polygon points="40,22 34,21 37,16" fill="{a}" />"###
        ),
        "badge" => format!(
            r###"{g}<circle cx="24" cy="15" r="9" fill="{m}" /><path d="M19 15 L22.6 18.6 L29 11.6" stroke="{a}" stroke-width="2.4" fill="none" /><polygon points="19,22 16,31 22,27 24,31 27,26" fill="{a}" />"###
        ),
        "sign" => format!(
            r###"{g}<polygon points="17,5 31,5 38,12 38,22 31,29 17,29 10,22 10,12" fill="{m}" /><rect x="16" y="14.6" width="16" height="4.4" fill="{a}" />"###
        ),
        "network" => format!(
            r###"{g}<path d="M10 24 L24 10 L38 24 M24 10 L24 27" stroke="{a}" stroke-width="1.8" /><circle cx="10" cy="24" r="3.6" fill="{m}" /><circle cx="38" cy="24" r="3.6" fill="{m}" /><circle cx="24" cy="10" r="3.6" fill="{m}" /><circle cx="24" cy="28" r="3" fill="{a}" />"###
        ),
        "float" => format!(
            r###"{g}<rect x="19" y="8" width="10" height="12" fill="{m}" />{}<polygon points="10,20 38,20 33,27 15,27" fill="{a}" /><path d="M2 31 Q 8 28 14 31 T 26 31 T 38 31 T 48 31" stroke="{m}" stroke-width="2" fill="none" />"###,
            win(22, 12)
        ),
        _ => {
            let mut s = format!(
                r###"{g}<rect x="13" y="12" width="22" height="18" fill="{m}" /><polygon points="10,12 24,4 38,12" fill="{a}" />"###
            );
            s.push_str(&win(18, 18));
            s.push_str(&win(27, 18));
            s.push_str(&format!(
                r###"<rect x="21" y="23" width="6" height="7" fill="{a}" />"###
            ));
            s
        }
    }
}

/// 企画ごとの個別イラスト（原本 ProjectArt）。
pub fn project_art_html(name: &str, effect_type: &str, mini: bool) -> String {
    let motif = project_motif(name)
        .or_else(|| effect_motif(effect_type))
        .unwrap_or("generic");
    let (main, accent) = art_colors(motif);
    format!(
        r###"<svg class="balku-art{}" viewBox="0 0 48 36" aria-hidden="true" focusable="false">{}</svg>"###,
        if mini { " balku-art-mini" } else { "" },
        art_shapes(motif, main, accent)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_covers_known_projects() {
        let html = project_art_html("高層ビル", "coins", false);
        assert!(html.contains("balku-art"));
        assert!(html.contains("#4a6b8a")); // tower の主色
        let fallback = project_art_html("未知の企画", "unknown", false);
        assert!(fallback.contains("#5d7d99")); // generic
        let by_effect = project_art_html("未知の企画", "income", false);
        assert!(by_effect.contains("#f5c518")); // power の主色
    }

    #[test]
    fn mat_face_classes() {
        let html = mat_face_html("超伝導体", true, true);
        assert!(html.contains("balku-matface-super balku-matface-mini"));
        assert!(html.contains("レア"));
        assert!(mat_face_html("ゴミ", false, false).contains("balku-matface-trash"));
    }
}
