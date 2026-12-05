//! オンライン対戦の共通枠組み（原本: web/app/games/online/OnlineShell.tsx）。
//!
//! ルーム作成/参加・待機ロビー・チャット・SE 切替・エラー表示を担い、
//! 対戦中/終了時の盤面は online_games の各 GameBoard へ委ねる。
//! Discord 連携（GamesShell の identity / shareRoomInvite）はこの移植環境に
//! 無いため、原本でも条件付きの「Discordで招待」ボタンと表示名の
//! Discord 既定値適用は行わない（原本の条件分岐で不在になるのと同じ）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use crate::dom::{btn, clear, el, elc, elt, on_click, push, text_input};
use crate::online_games::{self, GameBoard, GameMeta};
use crate::online_room::{CreateInput, RoomHandle};
use crate::sound::{
    load_sound_settings, play_se, save_sound_settings, unlock_audio, SoundSettings,
};
use crate::util::{document, window};

const SITE_URL: &str = "https://agobot.app";

struct Shell {
    meta: GameMeta,
    room: RoomHandle,
    board: RefCell<Box<dyn GameBoard>>,
    header: Element,
    body: Element,
    sound_btn: RefCell<Option<HtmlButtonElement>>,
    dyn_nodes: RefCell<Vec<Element>>,
    screen: RefCell<String>,
    player_count: RefCell<u32>,
    is_public: RefCell<bool>,
    join_code: RefCell<String>,
    invite_code: RefCell<Option<String>>,
    copied: RefCell<bool>,
    copied_link: RefCell<bool>,
    last_error: RefCell<String>,
    public_box: RefCell<Option<Element>>,
    lobby_panel: RefCell<Option<Element>>,
    footer: RefCell<Option<Element>>,
    game_area: RefCell<Option<Element>>,
    chat_input: RefCell<Option<HtmlInputElement>>,
    chat_list: RefCell<Option<Element>>,
    chat_send: RefCell<Option<HtmlButtonElement>>,
    chat_sending: RefCell<bool>,
}

/// ゲーム詳細ページのマウント要素からシェルを起動する。
pub fn mount(root: &Element, slug: &str) {
    let Some(meta) = online_games::meta(slug) else {
        return;
    };
    let Some(board) = online_games::create_board(slug) else {
        return;
    };
    let room = RoomHandle::new(slug);

    let shell_el = elc("div", "og-shell");
    let header = elc("div", "og-header");
    push(&header, &elt("h2", "og-title", meta.title));
    let soundbar = elc("div", "og-soundbar");
    soundbar.set_attribute("role", "group").ok();
    soundbar.set_attribute("aria-label", "サウンド設定").ok();
    let sound_btn = btn("og-sound-btn", "SE ON");
    push(&soundbar, &sound_btn);
    push(&header, &soundbar);
    push(&shell_el, &header);
    let body = el("div");
    push(&shell_el, &body);
    push(root, &shell_el);

    // 招待リンク（?room=）から開かれたら参加パネルを出す。
    let invite = invite_from_search();

    let st = Rc::new(Shell {
        player_count: RefCell::new(meta.min_players),
        meta,
        room,
        board: RefCell::new(board),
        header,
        body,
        sound_btn: RefCell::new(Some(sound_btn.clone())),
        dyn_nodes: RefCell::new(Vec::new()),
        screen: RefCell::new(String::new()),
        is_public: RefCell::new(true),
        join_code: RefCell::new(invite.clone().unwrap_or_default()),
        invite_code: RefCell::new(invite),
        copied: RefCell::new(false),
        copied_link: RefCell::new(false),
        last_error: RefCell::new(String::new()),
        public_box: RefCell::new(None),
        lobby_panel: RefCell::new(None),
        footer: RefCell::new(None),
        game_area: RefCell::new(None),
        chat_input: RefCell::new(None),
        chat_list: RefCell::new(None),
        chat_send: RefCell::new(None),
        chat_sending: RefCell::new(false),
    });

    // SE 切替（原本 toggleSe）
    {
        let st2 = st.clone();
        on_click(&sound_btn, move || {
            unlock_audio();
            let cur = load_sound_settings();
            let next = SoundSettings {
                bgm: cur.bgm,
                se: !cur.se,
            };
            save_sound_settings(next);
            if next.se {
                play_se("click");
            }
            render(&st2);
        });
    }

    // ルーム状態の変化で再描画（原本 useOnlineRoom の購読）
    {
        let st2 = st.clone();
        st.room.set_on_change(Rc::new(move || render(&st2)));
    }

    // 盤面の残り時間表示用 250ms ティック
    {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move || {
            if *st2.screen.borrow() == "game" {
                if let (Some(area), Some(view)) = (st2.game_area.borrow().clone(), st2.room.view())
                {
                    st2.board.borrow_mut().tick(&area, &view, &st2.room);
                }
            }
        }) as Box<dyn FnMut()>);
        window()
            .set_interval_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                250,
            )
            .ok();
        closure.forget();
    }

    render(&st);
}

/* --- 描画の統括 --- */

fn render(st: &Rc<Shell>) {
    // エラーが新しく立ったら SE（原本 useEffect [api.error]）
    let err = st.room.error();
    {
        let mut last = st.last_error.borrow_mut();
        if err != *last && !err.is_empty() {
            play_se("error");
        }
        *last = err.clone();
    }
    render_header(st);
    let session = st.room.session();
    let view = st.room.view();
    let screen = match (&session, &view) {
        (None, _) => "entry",
        (Some(_), None) => "connecting",
        (Some(_), Some(v)) => {
            if v.get("status").and_then(|s| s.as_str()) == Some("lobby") {
                "lobby"
            } else {
                "game"
            }
        }
    };
    if *st.screen.borrow() != screen {
        *st.screen.borrow_mut() = screen.to_string();
        build_body(st);
        return;
    }
    match screen {
        "entry" => render_public(st),
        "lobby" => {
            if let Some(v) = &view {
                render_lobby(st, v);
                update_chat(st, v);
            }
        }
        "game" => {
            if let Some(v) = &view {
                if let Some(area) = st.game_area.borrow().clone() {
                    st.board.borrow_mut().render(&area, v, &st.room);
                }
                render_footer(st, v);
                update_chat(st, v);
            }
        }
        _ => {}
    }
}

fn render_header(st: &Rc<Shell>) {
    // サウンドボタン
    let settings = load_sound_settings();
    if let Some(b) = st.sound_btn.borrow().clone() {
        b.set_text_content(Some(if settings.se { "SE ON" } else { "SE OFF" }));
        b.set_attribute(
            "class",
            if settings.se {
                "og-sound-btn og-sound-on"
            } else {
                "og-sound-btn"
            },
        )
        .ok();
        b.set_attribute("aria-pressed", if settings.se { "true" } else { "false" })
            .ok();
    }
    // 動的部分（ルームバー / エラー / 通知）を付け替える
    for node in st.dyn_nodes.borrow_mut().drain(..) {
        node.remove();
    }
    let mut nodes: Vec<Element> = Vec::new();
    if let Some(session) = st.room.session() {
        let bar = elc("div", "og-room-bar");
        push(&bar, &elt("span", "og-room-code", &session.code));
        let copy_btn = btn(
            "og-btn og-btn-small",
            if *st.copied.borrow() {
                "コピーしました"
            } else {
                "コードをコピー"
            },
        );
        {
            let st2 = st.clone();
            let code = session.code.clone();
            on_click(&copy_btn, move || copy_text(&st2, &code, true));
        }
        push(&bar, &copy_btn);
        let link_btn = btn(
            "og-btn og-btn-small",
            if *st.copied_link.borrow() {
                "コピーしました"
            } else {
                "招待リンクをコピー"
            },
        );
        {
            let st2 = st.clone();
            on_click(&link_btn, move || copy_invite_link(&st2));
        }
        push(&bar, &link_btn);
        push(
            &bar,
            &elt(
                "span",
                "og-sync",
                if st.room.sync_mode() == "sse" {
                    "接続中"
                } else {
                    "接続中（ポーリング）"
                },
            ),
        );
        nodes.push(bar);
    }
    let err = st.room.error();
    if !err.is_empty() {
        let e = elt("p", "og-error", &err);
        e.set_attribute("role", "alert").ok();
        nodes.push(e);
    }
    let notice = st.room.notice();
    if !notice.is_empty() {
        nodes.push(elt("p", "og-notice", &notice));
    }
    for node in &nodes {
        push(&st.header, node);
    }
    *st.dyn_nodes.borrow_mut() = nodes;
}

fn build_body(st: &Rc<Shell>) {
    clear(&st.body);
    *st.public_box.borrow_mut() = None;
    *st.lobby_panel.borrow_mut() = None;
    *st.footer.borrow_mut() = None;
    *st.game_area.borrow_mut() = None;
    *st.chat_input.borrow_mut() = None;
    *st.chat_list.borrow_mut() = None;
    *st.chat_send.borrow_mut() = None;
    match st.screen.borrow().as_str() {
        "entry" => build_entry(st),
        "connecting" => {
            let code = st.room.session().map(|s| s.code).unwrap_or_default();
            let p = elt(
                "p",
                "og-muted og-connecting",
                &format!("ルーム {code} に接続中…"),
            );
            push(&st.body, &p);
            let b = btn("og-btn og-btn-ghost", "接続をやめる");
            let room = st.room.clone();
            on_click(&b, move || room.disconnect());
            push(&st.body, &b);
        }
        "lobby" => {
            let main = elc("div", "og-main");
            let panel = elc("section", "og-panel og-lobby");
            push(&main, &panel);
            *st.lobby_panel.borrow_mut() = Some(panel);
            if let Some(chat) = build_chat(st) {
                push(&main, &chat);
            }
            push(&st.body, &main);
            if let Some(v) = st.room.view() {
                render_lobby(st, &v);
                update_chat(st, &v);
            }
        }
        "game" => {
            let main = elc("div", "og-main");
            let area = elc("div", "og-game-area");
            push(&main, &area);
            *st.game_area.borrow_mut() = Some(area.clone());
            if let Some(chat) = build_chat(st) {
                push(&main, &chat);
            }
            push(&st.body, &main);
            let footer = elc("div", "og-actions og-footer-actions");
            push(&st.body, &footer);
            *st.footer.borrow_mut() = Some(footer);
            if let Some(v) = st.room.view() {
                st.board.borrow_mut().render(&area, &v, &st.room);
                render_footer(st, &v);
                update_chat(st, &v);
            }
        }
        _ => {}
    }
}

/* --- 入室画面 --- */

fn name_field(st: &Rc<Shell>) -> Element {
    let label = elc("label", "og-field");
    push(&label, &elt("span", "", "あなたの名前"));
    let input = text_input("og-input", "2〜24文字");
    input.set_max_length(24);
    input.set_value(&st.room.display_name());
    {
        let room = st.room.clone();
        let input2 = input.clone();
        let closure = Closure::wrap(Box::new(move || {
            room.set_display_name(&input2.value());
        }) as Box<dyn FnMut()>);
        input
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&label, &input);
    label
}

fn build_entry(st: &Rc<Shell>) {
    let entry = elc("div", "og-entry");

    // 招待パネル（?room= から開かれた場合）
    if let Some(code) = st.invite_code.borrow().clone() {
        let panel = elc("section", "og-panel og-invite-panel");
        push(&panel, &elt("h3", "", &format!("ルーム {code} への招待")));
        push(&panel, &name_field(st));
        let actions = elc("div", "og-actions");
        let join = btn("og-btn og-btn-primary", "このルームに参加");
        join.set_disabled(st.room.busy());
        {
            let st2 = st.clone();
            let code2 = code.clone();
            on_click(&join, move || {
                let st3 = st2.clone();
                st2.room.join_room_cb(
                    &code2,
                    &st2.room.display_name(),
                    Rc::new(move |ok| {
                        if ok {
                            *st3.invite_code.borrow_mut() = None;
                            clear_room_param();
                        }
                    }),
                );
            });
        }
        push(&actions, &join);
        let close = btn("og-btn og-btn-ghost", "閉じる");
        {
            let st2 = st.clone();
            on_click(&close, move || {
                *st2.invite_code.borrow_mut() = None;
                build_body(&st2);
            });
        }
        push(&actions, &close);
        push(&panel, &actions);
        push(&entry, &panel);
    }

    // 作成 / 参加パネル
    let panel = elc("section", "og-panel");
    push(&panel, &elt("h3", "", "ルームを作成 / 参加"));
    push(&panel, &name_field(st));
    let range = st.meta.max_players > st.meta.min_players;
    if range {
        let field = elc("div", "og-field");
        push(&field, &elt("span", "", "人数（作成時）"));
        let seg = elc("div", "og-segmented");
        seg.set_attribute("role", "group").ok();
        seg.set_attribute("aria-label", "人数").ok();
        for n in st.meta.min_players..=st.meta.max_players {
            let selected = *st.player_count.borrow() == n;
            let b = btn(
                if selected { "og-segmented-active" } else { "" },
                &format!("{n}人"),
            );
            b.set_attribute("aria-pressed", if selected { "true" } else { "false" })
                .ok();
            let st2 = st.clone();
            on_click(&b, move || {
                *st2.player_count.borrow_mut() = n;
                build_body(&st2);
            });
            push(&seg, &b);
        }
        push(&field, &seg);
        push(&panel, &field);
    }
    // ゲーム固有の作成オプション（daifugo / werewolf / wordwolf）
    st.board.borrow_mut().create_options(&panel, &st.room);
    // 公開チェック
    let check = elc("label", "og-check");
    let checkbox = text_input("", "");
    checkbox.set_type("checkbox");
    checkbox.set_checked(*st.is_public.borrow());
    {
        let st2 = st.clone();
        let checkbox2 = checkbox.clone();
        let closure = Closure::wrap(Box::new(move || {
            *st2.is_public.borrow_mut() = checkbox2.checked();
        }) as Box<dyn FnMut()>);
        checkbox
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&check, &checkbox);
    text_node(&check, " 公開ルームにする（一覧に載せる）");
    push(&panel, &check);
    // 作成ボタン
    let create = btn("og-btn og-btn-primary", "ルームを作成");
    create.set_disabled(st.room.busy());
    {
        let st2 = st.clone();
        on_click(&create, move || {
            let options = st2.board.borrow().create_options_value();
            st2.room.create_room(CreateInput {
                display_name: st2.room.display_name(),
                max_players: if range {
                    Some(*st2.player_count.borrow())
                } else {
                    None
                },
                is_public: *st2.is_public.borrow(),
                options,
                avatar_url: None,
            });
        });
    }
    push(&panel, &create);
    // 参加行
    let join_row = elc("div", "og-join-row");
    let code_input = text_input("og-input og-code-input", "コード6文字");
    code_input.set_max_length(6);
    code_input.set_attribute("aria-label", "ルームコード").ok();
    code_input.set_value(&st.join_code.borrow());
    {
        let st2 = st.clone();
        let input2 = code_input.clone();
        let closure = Closure::wrap(Box::new(move || {
            let upper = input2.value().to_uppercase();
            input2.set_value(&upper);
            *st2.join_code.borrow_mut() = upper;
        }) as Box<dyn FnMut()>);
        code_input
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&join_row, &code_input);
    let join = btn("og-btn", "参加");
    join.set_disabled(st.room.busy());
    {
        let st2 = st.clone();
        on_click(&join, move || {
            let code = st2.join_code.borrow().clone();
            st2.room.join_room(&code, &st2.room.display_name());
        });
    }
    push(&join_row, &join);
    push(&panel, &join_row);
    push(&entry, &panel);

    // 公開ルームパネル
    let public_panel = elc("section", "og-panel");
    push(&public_panel, &elt("h3", "", "公開ルーム"));
    let public_box = el("div");
    push(&public_panel, &public_box);
    *st.public_box.borrow_mut() = Some(public_box);
    push(&entry, &public_panel);

    push(&st.body, &entry);
    render_public(st);
}

fn render_public(st: &Rc<Shell>) {
    let Some(box_el) = st.public_box.borrow().clone() else {
        return;
    };
    clear(&box_el);
    let rooms = st.room.public_rooms();
    if rooms.is_empty() {
        push(
            &box_el,
            &elt("p", "og-muted", "いま入れる公開ルームはありません。"),
        );
        return;
    }
    let list = elc("div", "og-public-list");
    for room in &rooms {
        let code = room
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let row = elc("div", "og-public-row");
        push(&row, &elt("span", "og-public-code", &code));
        let count = room.get("playerCount").and_then(|v| v.as_i64());
        let max = room.get("maxPlayers").and_then(|v| v.as_i64());
        if let Some(count) = count {
            let label = match max {
                Some(max) => format!("{count} / {max} 人"),
                None => format!("{count} 人"),
            };
            push(&row, &elt("span", "og-muted", &label));
        }
        let full = matches!((count, max), (Some(c), Some(m)) if c >= m);
        let join = btn("og-btn", "参加");
        join.set_disabled(st.room.busy() || full);
        {
            let st2 = st.clone();
            let code2 = code.clone();
            on_click(&join, move || {
                st2.room.join_room(&code2, &st2.room.display_name());
            });
        }
        push(&row, &join);
        push(&list, &row);
    }
    push(&box_el, &list);
}

/* --- ロビー --- */

fn render_lobby(st: &Rc<Shell>, view: &Value) {
    let Some(panel) = st.lobby_panel.borrow().clone() else {
        return;
    };
    clear(&panel);
    let players = view
        .get("players")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let max_players = view.get("maxPlayers").and_then(|v| v.as_i64()).unwrap_or(0);
    let min_players = view.get("minPlayers").and_then(|v| v.as_i64()).unwrap_or(0);
    let is_host = view.pointer("/player/isHost").and_then(|v| v.as_bool()) == Some(true);
    let my_seat = view
        .pointer("/player/seat")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    let cpu_supported = view.get("cpuSupported").and_then(|v| v.as_bool()) == Some(true);
    let busy = st.room.busy();

    push(&panel, &elt("h3", "", "待機中"));
    push(
        &panel,
        &elt(
            "p",
            "og-muted",
            "招待リンクかコードを共有すると、他のプレイヤーが参加できます。",
        ),
    );
    let list = elc("div", "og-player-list");
    for p in &players {
        let seat = p.get("seat").and_then(|v| v.as_i64()).unwrap_or(-1);
        let is_cpu = online_games::is_cpu_seat(view, seat);
        let row = elc(
            "div",
            if seat == my_seat {
                "og-player-row og-player-me"
            } else {
                "og-player-row"
            },
        );
        let name_span = elc("span", "og-player-name");
        if let Some(avatar) = p.get("avatar").and_then(|v| v.as_str()) {
            if !avatar.is_empty() {
                let img = el("img");
                img.set_attribute("class", "og-avatar").ok();
                img.set_attribute("src", avatar).ok();
                img.set_attribute("alt", "").ok();
                img.set_attribute("width", "24").ok();
                img.set_attribute("height", "24").ok();
                push(&name_span, &img);
            }
        }
        let mut label = p
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        if seat == my_seat {
            label.push_str("（あなた）");
        }
        text_node(&name_span, &label);
        if p.get("isHost").and_then(|v| v.as_bool()) == Some(true) {
            push(&name_span, &elt("span", "og-badge og-badge-host", "ホスト"));
        }
        if is_cpu {
            push(&name_span, &elt("span", "og-badge og-badge-cpu", "CPU"));
        }
        push(&row, &name_span);
        if is_host && is_cpu {
            let remove = btn("og-btn og-btn-ghost og-btn-small", "外す");
            remove.set_disabled(busy);
            let room = st.room.clone();
            on_click(&remove, move || room.set_cpu("remove", Some(seat)));
            push(&row, &remove);
        }
        push(&list, &row);
    }
    push(&panel, &list);
    push(
        &panel,
        &elt(
            "p",
            "og-muted",
            &format!("{} / {} 人", players.len(), max_players),
        ),
    );
    let shortage = (min_players - players.len() as i64).max(0);
    let actions = elc("div", "og-actions");
    if is_host {
        let start = btn("og-btn og-btn-primary", "対戦を開始");
        start.set_disabled(busy || shortage > 0);
        let room = st.room.clone();
        on_click(&start, move || room.start());
        push(&actions, &start);
    } else {
        push(
            &actions,
            &elt("p", "og-muted", "ホストの開始を待っています…"),
        );
    }
    if is_host && cpu_supported && (players.len() as i64) < max_players {
        let add = btn("og-btn", "CPUを追加");
        add.set_disabled(busy);
        let room = st.room.clone();
        on_click(&add, move || room.set_cpu("add", None));
        push(&actions, &add);
    }
    let invite = btn(
        "og-btn",
        if *st.copied_link.borrow() {
            "コピーしました"
        } else {
            "招待リンクをコピー"
        },
    );
    {
        let st2 = st.clone();
        on_click(&invite, move || copy_invite_link(&st2));
    }
    push(&actions, &invite);
    let leave = btn("og-btn og-btn-ghost", "退出");
    leave.set_disabled(busy);
    let room = st.room.clone();
    on_click(&leave, move || room.leave());
    push(&actions, &leave);
    push(&panel, &actions);
    if is_host && shortage > 0 {
        push(
            &panel,
            &elt(
                "p",
                "og-muted",
                &format!("あと{shortage}人で開始できます。参加者を待つか、CPUを追加してください。"),
            ),
        );
    }
}

/* --- 対戦画面のフッター --- */

fn render_footer(st: &Rc<Shell>, view: &Value) {
    let Some(footer) = st.footer.borrow().clone() else {
        return;
    };
    clear(&footer);
    let finished = view.get("status").and_then(|v| v.as_str()) == Some("finished");
    let is_host = view.pointer("/player/isHost").and_then(|v| v.as_bool()) == Some(true);
    let busy = st.room.busy();
    if finished && is_host {
        let restart = btn("og-btn og-btn-primary", "再戦（ロビーへ戻る）");
        restart.set_disabled(busy);
        let room = st.room.clone();
        on_click(&restart, move || room.restart());
        push(&footer, &restart);
    }
    if finished && !is_host {
        push(
            &footer,
            &elt("p", "og-muted", "再戦の準備はホストが行います。"),
        );
    }
    let leave = btn("og-btn og-btn-ghost", "退出");
    leave.set_disabled(busy);
    let room = st.room.clone();
    on_click(&leave, move || room.leave());
    push(&footer, &leave);
}

/* --- チャット --- */

fn build_chat(st: &Rc<Shell>) -> Option<Element> {
    let view = st.room.view()?;
    if view.get("chatEnabled").and_then(|v| v.as_bool()) != Some(true) {
        return None;
    }
    let section = elc("section", "og-chat");
    section.set_attribute("aria-label", "ルームチャット").ok();
    push(&section, &elt("h3", "og-chat-title", "チャット"));
    let list = elc("div", "og-chat-list");
    push(&section, &list);
    *st.chat_list.borrow_mut() = Some(list);

    let form = elc("form", "og-chat-form");
    let input = text_input("og-chat-input", "メッセージ（200文字まで）");
    input.set_max_length(200);
    input.set_attribute("aria-label", "チャットメッセージ").ok();
    let send = btn("og-btn og-btn-primary og-chat-send", "送信");
    send.set_type("submit");
    send.set_disabled(true);
    *st.chat_input.borrow_mut() = Some(input.clone());
    *st.chat_send.borrow_mut() = Some(send.clone());
    {
        let st2 = st.clone();
        let input2 = input.clone();
        let send2 = send.clone();
        let closure = Closure::wrap(Box::new(move || {
            let empty = input2.value().trim().is_empty();
            send2.set_disabled(empty || *st2.chat_sending.borrow());
        }) as Box<dyn FnMut()>);
        input
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::Event| {
            event.prevent_default();
            send_chat(&st2);
        }) as Box<dyn FnMut(web_sys::Event)>);
        form.add_event_listener_with_callback("submit", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&form, &input);
    push(&form, &send);
    push(&section, &form);
    Some(section)
}

fn send_chat(st: &Rc<Shell>) {
    if *st.chat_sending.borrow() {
        return;
    }
    let Some(input) = st.chat_input.borrow().clone() else {
        return;
    };
    let text = input.value().trim().to_string();
    if text.is_empty() {
        return;
    }
    *st.chat_sending.borrow_mut() = true;
    if let Some(send) = st.chat_send.borrow().clone() {
        send.set_disabled(true);
    }
    let st2 = st.clone();
    st.room.post_chat_cb(
        &text,
        Rc::new(move |ok| {
            *st2.chat_sending.borrow_mut() = false;
            if ok {
                if let Some(input) = st2.chat_input.borrow().clone() {
                    input.set_value("");
                }
                play_se("click");
            }
            if let Some(send) = st2.chat_send.borrow().clone() {
                let empty = st2
                    .chat_input
                    .borrow()
                    .clone()
                    .map(|i| i.value().trim().is_empty())
                    .unwrap_or(true);
                send.set_disabled(empty);
            }
        }),
    );
}

fn update_chat(st: &Rc<Shell>, view: &Value) {
    let Some(list) = st.chat_list.borrow().clone() else {
        return;
    };
    clear(&list);
    let messages = view
        .get("chat")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let my_seat = view
        .pointer("/player/seat")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if messages.is_empty() {
        push(
            &list,
            &elt("p", "og-chat-empty", "まだメッセージはありません。"),
        );
    } else {
        for m in &messages {
            let mine = m.get("playerId").and_then(|v| v.as_i64()) == Some(my_seat);
            let row = elc(
                "div",
                if mine {
                    "og-chat-msg og-chat-mine"
                } else {
                    "og-chat-msg"
                },
            );
            let meta = elc("span", "og-chat-meta");
            text_node(&meta, m.get("name").and_then(|v| v.as_str()).unwrap_or("?"));
            let at = m.get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
            push(&meta, &elt("span", "og-chat-time", &format_time(at)));
            push(&row, &meta);
            push(
                &row,
                &elt(
                    "span",
                    "og-chat-text",
                    m.get("text").and_then(|v| v.as_str()).unwrap_or(""),
                ),
            );
            push(&list, &row);
        }
    }
    // 末尾へスクロール（原本の追従）
    if let Ok(html_el) = list.clone().dyn_into::<web_sys::HtmlElement>() {
        html_el.set_scroll_top(html_el.scroll_height());
    }
}

/// ミリ秒時刻を "HH:MM" にする（原本 toLocaleTimeString("ja-JP") の時分のみ）。
fn format_time(ms: f64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    format!("{:02}:{:02}", date.get_hours(), date.get_minutes())
}

/* --- コピー / 招待 --- */

fn invite_url(st: &Rc<Shell>) -> Option<String> {
    let session = st.room.session()?;
    Some(format!(
        "{SITE_URL}/games/{}?room={}",
        st.meta.slug, session.code
    ))
}

fn copy_invite_link(st: &Rc<Shell>) {
    let Some(url) = invite_url(st) else {
        return;
    };
    copy_text(st, &url, false);
}

fn copy_text(st: &Rc<Shell>, text: &str, is_code: bool) {
    let promise = window().navigator().clipboard().write_text(text);
    let st2 = st.clone();
    let text_owned = text.to_string();
    spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => {
                if is_code {
                    *st2.copied.borrow_mut() = true;
                } else {
                    *st2.copied_link.borrow_mut() = true;
                }
                render(&st2);
                let st3 = st2.clone();
                let closure = Closure::wrap(Box::new(move || {
                    *st3.copied.borrow_mut() = false;
                    *st3.copied_link.borrow_mut() = false;
                    render(&st3);
                }) as Box<dyn FnMut()>);
                window()
                    .set_timeout_with_callback_and_timeout_and_arguments_0(
                        closure.as_ref().unchecked_ref(),
                        1500,
                    )
                    .ok();
                closure.forget();
            }
            Err(_) => fallback_notice(&st2, &text_owned, is_code),
        }
    });
}

fn fallback_notice(st: &Rc<Shell>, text: &str, is_code: bool) {
    if is_code {
        st.room.set_notice(&format!("ルームコード: {text}"));
    } else {
        st.room.set_notice(&format!("招待リンク: {text}"));
    }
}

/* --- 小物 --- */

fn text_node(parent: &Element, text: &str) {
    let node = document().create_text_node(text);
    parent.append_child(node.as_ref()).ok();
}

/// URL の ?room= から招待コードを読む（原本 roomCodeFromSearch）。
fn invite_from_search() -> Option<String> {
    let search = window().location().search().ok()?;
    for pair in search.trim_start_matches('?').split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some("room") {
            let raw = it.next().unwrap_or("");
            let decoded = js_sys::decode_uri_component(raw).ok()?.as_string()?;
            return crate::online_room::normalize_code(&decoded);
        }
    }
    None
}

/// 参加後に ?room= を URL から消す（原本 joinInvite の history 処理）。
fn clear_room_param() {
    let Ok(href) = window().location().href() else {
        return;
    };
    let Ok(url) = web_sys::Url::new(&href) else {
        return;
    };
    url.search_params().delete("room");
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url.href()));
    }
}
