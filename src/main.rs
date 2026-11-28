mod protocol;
mod script_hub;
mod scripts;

use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, DrawingArea,
    EventControllerKey, EventSequenceState, GestureClick, GestureDrag, Label, ListBox,
    Orientation, Paned, ScrolledWindow,
};
use sourceview5::prelude::*;
use sourceview5::{Buffer, LanguageManager, StyleSchemeManager, View};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use protocol::{Client, Event, SCRIPT_NAME, socket_path};

const APP_ID: &str = "com.example.relapse_ui";

const SYNAPSE_DARK_SCHEME_XML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<style-scheme id="synapse-x-dark" name="Synapse X Dark" version="1.0">
<author>Relapse UI</author>
<description>Dark charcoal scheme for Synapse X style editor</description>

<color name="bg_dark" value="#1e1e1e"/>
<color name="bg_gutter" value="#1e1e1e"/>
<color name="bg_current_line" value="#252525"/>
<color name="fg_text" value="#dcdcdc"/>
<color name="fg_line_num" value="#767676"/>
<color name="selection_bg" value="#2d3b4d"/>
<color name="keyword_blue" value="#569cd6"/>
<color name="string_orange" value="#ce9178"/>
<color name="comment_green" value="#6a9955"/>
<color name="number_green" value="#b5cea8"/>
<color name="function_yellow" value="#dcdcaa"/>
<color name="type_teal" value="#4ec9b0"/>

<style name="text" foreground="fg_text" background="bg_dark"/>
<style name="current-line" background="bg_current_line"/>
<style name="current-line-number" foreground="#9e9e9e" background="bg_current_line"/>
<style name="line-numbers" foreground="fg_line_num" background="bg_gutter"/>
<style name="right-margin" foreground="#333333" background="#333333"/>
<style name="selection" background="selection_bg"/>

<style name="def:comment" foreground="comment_green" italic="true"/>
<style name="def:shebang" foreground="comment_green"/>
<style name="def:keyword" foreground="keyword_blue" bold="true"/>
<style name="def:statement" foreground="keyword_blue"/>
<style name="def:type" foreground="type_teal"/>
<style name="def:boolean" foreground="keyword_blue"/>
<style name="def:special-constant" foreground="keyword_blue"/>
<style name="def:constant" foreground="number_green"/>
<style name="def:number" foreground="number_green"/>
<style name="def:string" foreground="string_orange"/>
<style name="def:character" foreground="string_orange"/>
<style name="def:special-char" foreground="#d7ba7d"/>
<style name="def:function" foreground="function_yellow"/>
<style name="def:identifier" foreground="fg_text"/>
<style name="def:operator" foreground="#b4b4b4"/>
<style name="def:error" foreground="#f44747" underline="single"/>
</style-scheme>
"##;

const SYNAPSE_CSS: &str = r##"
window,
window:backdrop {
background-color: #242424;
color: #e0e0e0;
border-radius: 0px;
border: 1px solid #181818;
}

.sx-titlebar,
.sx-titlebar:backdrop {
background-color: #262626;
background-image: none;
min-height: 30px;
padding: 0 8px;
border-bottom: 1px solid #1b1b1b;
}

.sx-window-title {
color: #e4e4e4;
font-size: 12px;
font-weight: 500;
}

.sx-win-btn {
background: transparent;
background-image: none;
border: 1px solid transparent;
box-shadow: none;
color: #b8b8b8;
min-width: 26px;
min-height: 24px;
padding: 0 5px;
border-radius: 6px;
font-size: 12px;
}

.sx-win-btn:hover {
background-color: #363636;
color: #ffffff;
border-color: #484848;
}

.sx-tabbar,
.sx-tabbar:backdrop {
background-color: #202020;
background-image: none;
min-height: 28px;
border-bottom: 1px solid #191919;
}

.sx-tab {
background-color: #202020;
background-image: none;
border: none;
border-right: 1px solid #191919;
border-radius: 0px;
padding: 4px 8px 4px 10px;
min-height: 26px;
box-shadow: none;
}

.sx-tab:hover {
background-color: #272727;
}

.sx-tab-active,
.sx-tab-active:backdrop {
background-color: #2c2c2c;
background-image: none;
border-top: 2px solid #d47a2a;
}

.sx-tab-label {
color: #b5b5b5;
font-size: 12px;
}

.sx-tab-active .sx-tab-label {
color: #f0f0f0;
font-weight: 500;
}

.sx-tab-close {
background: transparent;
background-image: none;
border: none;
box-shadow: none;
color: #8f8f8f;
min-width: 18px;
min-height: 18px;
padding: 0;
margin-left: 6px;
border-radius: 5px;
font-size: 11px;
}

.sx-tab-close:hover {
color: #ffffff;
background-color: #3c3c3c;
border-radius: 5px;
}

.sx-add-tab-btn {
background: transparent;
background-image: none;
border: 1px solid transparent;
box-shadow: none;
color: #c4c4c4;
padding: 3px 11px;
border-radius: 6px;
font-size: 14px;
font-weight: 600;
}

.sx-add-tab-btn:hover {
background-color: #2d2d2d;
color: #ffffff;
}

.sx-editor-scroll,
.sx-editor-scroll > scrollbar,
.sx-editor-scroll > scrollbar slider {
background-color: #1e1e1e;
background-image: none;
}

.sx-editor-scroll > scrollbar slider {
background-color: #3a3a3a;
border-radius: 3px;
min-width: 6px;
min-height: 6px;
}

.sx-editor-scroll > scrollbar slider:hover {
background-color: #505050;
}

/* Explicit dark gutter rules across active and backdrop states */
textview.sourceview,
textview.sourceview:backdrop,
textview.sourceview text,
textview.sourceview text:backdrop {
background-color: #1e1e1e;
background-image: none;
color: #dcdcdc;
font-family: "JetBrains Mono", "Fira Code", "DejaVu Sans Mono", monospace;
font-size: 11pt;
}

textview.sourceview gutter,
textview.sourceview gutter:backdrop,
textview.sourceview gutter.left,
textview.sourceview gutter.left:backdrop,
textview.sourceview gutter renderer,
textview.sourceview gutter renderer:backdrop {
background-color: #1e1e1e;
background-image: none;
color: #787878;
border: none;
box-shadow: none;
}

textview.sourceview gutter.left,
textview.sourceview gutter.left:backdrop {
border-right: 1px solid #2b2b2b;
padding-left: 4px;
padding-right: 6px;
}

.sx-sidebar,
.sx-sidebar:backdrop {
background-color: #2c2c2c;
background-image: none;
border-left: 1px solid #1b1b1b;
min-width: 145px;
}

.sx-sidebar-placeholder {
color: #888888;
font-size: 11px;
padding: 8px 10px;
}

.sx-sidebar-header {
background-color: #262626;
background-image: none;
padding: 4px 6px;
border-bottom: 1px solid #1b1b1b;
}

.sx-sidebar-script {
color: #cfcfcf;
font-size: 11px;
}

.sx-sidebar-list,
.sx-sidebar-list row {
background-color: transparent;
background-image: none;
color: #cfcfcf;
font-size: 12px;
}

.sx-sidebar-list row:hover {
background-color: #363636;
}

.sx-bottombar,
.sx-bottombar:backdrop {
background-color: #232323;
background-image: none;
padding: 6px 8px;
border-top: 1px solid #181818;
}

.sx-action-btn {
background-color: #323232;
background-image: none;
color: #d6d6d6;
border: 1px solid #222222;
border-radius: 7px;
padding: 6px 14px;
min-height: 30px;
font-size: 12px;
font-weight: 400;
box-shadow: none;
}

.sx-action-btn:hover {
background-color: #3d3d3d;
color: #ffffff;
border-color: #464646;
}

.sx-action-btn:active {
background-color: #292929;
}

.sx-status {
color: #9a9a9a;
font-size: 11px;
min-width: 110px;
padding: 0 8px;
}

.sx-status.online { color: #6ee7b7; }
.sx-status.waiting { color: #fcd34d; }
.sx-status.offline { color: #fca5a5; }

.sx-titlebar .sx-status {
margin-left: 8px;
min-width: 0;
}

.sx-hub-window,
.sx-hub-window:backdrop {
background-color: #242424;
color: #e0e0e0;
border: 1px solid #181818;
}

.sx-hub-header,
.sx-hub-header:backdrop,
.sx-hub-footer,
.sx-hub-footer:backdrop {
background-color: #262626;
background-image: none;
padding: 6px 8px;
border-bottom: 1px solid #181818;
}

.sx-hub-footer {
border-bottom: none;
border-top: 1px solid #181818;
}

.sx-hub-title {
color: #f0f0f0;
font-size: 13px;
font-weight: 600;
min-width: 92px;
}

.sx-hub-header entry {
background-color: #1c1c1c;
color: #e0e0e0;
border: 1px solid #3a3a3a;
border-radius: 8px;
padding: 5px 10px;
min-height: 28px;
}

.sx-hub-grid {
background-color: transparent;
background-image: none;
padding: 6px;
}

.sx-hub-grid flowboxchild {
background-color: #2a2a2a;
background-image: none;
color: #d0d0d0;
border: 1px solid #363636;
border-radius: 10px;
padding: 0;
}

.sx-hub-grid flowboxchild:selected {
background-color: #3b3b3b;
border-color: #e8a45c;
}

.sx-hub-row-box {
padding: 6px;
}

.sx-hub-row-title {
color: #e8e8e8;
font-size: 12px;
font-weight: 500;
}

.sx-hub-thumb {
background-color: #1a1a1a;
border-radius: 3px;
min-width: 160px;
min-height: 90px;
}

.sx-hub-row-meta {
color: #b0b0b0;
font-size: 10px;
}

.sx-hub-row-stats {
color: #7a7a7a;
font-size: 10px;
}

.sx-hub-badge {
color: #fcd34d;
font-size: 9px;
border: 1px solid #6b5a20;
border-radius: 2px;
padding: 0 4px;
min-width: 0;
}

.sx-hub-status {
color: #9a9a9a;
font-size: 11px;
}

.sx-credits-window,
.sx-credits-window:backdrop {
background-color: #242424;
color: #e0e0e0;
border: 1px solid #181818;
}

.sx-credits-content {
padding: 18px;
}

.sx-credits-app {
color: #f0f0f0;
font-size: 16px;
font-weight: 700;
}

.sx-credits-made {
color: #e8a45c;
font-size: 12px;
font-weight: 600;
}

.sx-credits-note {
color: #909090;
font-size: 10px;
}

.sx-credits-section {
color: #cfcfcf;
font-size: 11px;
font-weight: 600;
margin-top: 8px;
}

button.sx-credits-link {
color: #7dd3fc;
font-size: 11px;
}
"##;

struct ScriptTab {
    title: String,
    buffer: Buffer,
}

struct AppState {
    tabs: Vec<ScriptTab>,
    active_idx: usize,
    next_script_num: usize,
    client: Client,
    session: i64,
    script_id: i64,
    ready: bool,
}

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_data(SYNAPSE_CSS);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
    }
}

fn load_dark_scheme() -> Option<sourceview5::StyleScheme> {
    let dir = std::env::temp_dir().join("relapse_ui_schemes");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("synapse-x-dark.xml");
    let _ = std::fs::write(&path, SYNAPSE_DARK_SCHEME_XML);

    let manager = StyleSchemeManager::default();
    if let Some(path_str) = path.to_str() {
        manager.append_search_path(path_str);
    }
    manager.force_rescan();
    manager.scheme("synapse-x-dark")
}

fn create_lua_buffer(scheme: Option<&sourceview5::StyleScheme>, initial_text: &str) -> Buffer {
    let lang_manager = LanguageManager::default();
    let lua_lang = lang_manager.language("lua");

    let buffer = if let Some(ref lang) = lua_lang {
        Buffer::with_language(lang)
    } else {
        Buffer::new(None)
    };

    buffer.set_highlight_syntax(true);
    if let Some(s) = scheme {
        buffer.set_style_scheme(Some(s));
    }
    buffer.set_text(initial_text);
    buffer
}

fn create_editor_view(buffer: &Buffer) -> View {
    let view = View::with_buffer(buffer);
    view.set_show_line_numbers(true);
    view.set_highlight_current_line(true);
    view.set_auto_indent(true);
    view.set_indent_on_tab(true);
    view.set_tab_width(4);
    view.set_indent_width(4);
    view.set_insert_spaces_instead_of_tabs(false);
    view.set_monospace(true);
    view.set_left_margin(8);
    view.set_right_margin(8);
    view.set_top_margin(6);
    view.set_bottom_margin(6);
    view.set_hexpand(true);
    view.set_vexpand(true);
    view.add_css_class("sourceview");
    view
}

fn build_logo_mark() -> DrawingArea {
    let area = DrawingArea::new();
    area.set_content_width(24);
    area.set_content_height(20);
    area.set_valign(gtk4::Align::Center);
    area.set_draw_func(|_, cr, width, height| {
        let w = width as f64;
        let h = height as f64;
        cr.set_source_rgb(0.92, 0.92, 0.92);
        cr.set_line_width(2.2);
        cr.move_to(w * 0.58, h * 0.25);
        cr.line_to(w * 0.24, h * 0.25);
        cr.line_to(w * 0.24, h * 0.50);
        cr.line_to(w * 0.58, h * 0.50);
        cr.line_to(w * 0.58, h * 0.78);
        cr.line_to(w * 0.22, h * 0.78);
        let _ = cr.stroke();

        cr.set_source_rgb(0.88, 0.49, 0.16);
        cr.set_line_width(1.6);
        cr.move_to(w * 0.64, h * 0.20);
        cr.line_to(w * 0.86, h * 0.44);
        cr.move_to(w * 0.86, h * 0.20);
        cr.line_to(w * 0.64, h * 0.44);
        let _ = cr.stroke();
    });
    area
}

fn build_credits_window(app: &Application, parent: &ApplicationWindow) -> gtk4::Window {
    let window = gtk4::Window::builder()
        .application(app)
        .title("Credits")
        .default_width(420)
        .default_height(300)
        .decorated(false)
        .transient_for(parent)
        .build();
    window.add_css_class("sx-credits-window");

    let root = GtkBox::new(Orientation::Vertical, 0);

    let header = GtkBox::new(Orientation::Horizontal, 6);
    header.add_css_class("sx-hub-header");
    let title = Label::new(Some("Credits"));
    title.add_css_class("sx-hub-title");
    title.set_halign(gtk4::Align::Start);
    title.set_hexpand(true);
    let close = Button::with_label("X");
    close.add_css_class("sx-win-btn");
    let win_close = window.clone();
    close.connect_clicked(move |_| win_close.close());
    header.append(&title);
    header.append(&close);

    let drag = GestureDrag::new();
    drag.set_button(1);
    let drag_window = window.clone();
    let drag_header = header.clone();
    let drag_close = close.clone();
    drag.connect_drag_begin(move |gesture, start_x, start_y| {
        if let Some(hit) = drag_header.pick(start_x, start_y, gtk4::PickFlags::DEFAULT) {
            if hit.is_ancestor(&drag_close) || hit == *drag_close.upcast_ref::<gtk4::Widget>() {
                gesture.set_state(EventSequenceState::Denied);
                return;
            }
        }
        if let Some(surface) = drag_window.native().and_then(|native| native.surface()) {
            if let Ok(toplevel) = surface.downcast::<gtk4::gdk::Toplevel>() {
                if let Some(device) = gesture.device() {
                    let timestamp = gesture.current_event_time();
                    toplevel.begin_move(&device, 1, start_x, start_y, timestamp);
                }
            }
        }
    });
    header.add_controller(drag);
    root.append(&header);

    let content = GtkBox::new(Orientation::Vertical, 10);
    content.add_css_class("sx-credits-content");

    let app_name = Label::new(Some("Relapse Synapse UI"));
    app_name.add_css_class("sx-credits-app");
    let made = Label::new(Some("Made by tekkenbugatti"));
    made.add_css_class("sx-credits-made");
    let note = Label::new(Some(
        "A Synapse X-style UI front-end for Relapse.\nUI only - no injection or local script execution.",
    ));
    note.add_css_class("sx-credits-note");
    note.set_wrap(true);
    note.set_justify(gtk4::Justification::Center);

    let socials = Label::new(Some("Socials"));
    socials.add_css_class("sx-credits-section");
    let youtube = gtk4::LinkButton::with_label(
        "https://www.youtube.com/@tekkenbugatti",
        "YouTube - @tekkenbugatti",
    );
    youtube.add_css_class("sx-credits-link");
    youtube.set_halign(gtk4::Align::Center);
    let github = gtk4::LinkButton::with_label(
        "https://github.com/tekkenbugatti",
        "GitHub - tekkenbugatti",
    );
    github.add_css_class("sx-credits-link");
    github.set_halign(gtk4::Align::Center);

    content.append(&app_name);
    content.append(&made);
    content.append(&note);
    content.append(&socials);
    content.append(&youtube);
    content.append(&github);
    root.append(&content);
    window.set_child(Some(&root));
    window
}

fn show_credits_window(
    app: &Application,
    parent: &ApplicationWindow,
    holder: &Rc<RefCell<Option<gtk4::Window>>>,
) {
    if let Some(existing) = holder.borrow().as_ref() {
        existing.present();
        return;
    }

    let credits = build_credits_window(app, parent);
    let close_holder = Rc::clone(holder);
    credits.connect_close_request(move |_| {
        *close_holder.borrow_mut() = None;
        gtk4::glib::Propagation::Proceed
    });
    *holder.borrow_mut() = Some(credits.clone());
    credits.present();
}

fn build_titlebar(
    app: &Application,
    window: &ApplicationWindow,
    status: &Label,
    credits_holder: &Rc<RefCell<Option<gtk4::Window>>>,
) -> GtkBox {
    let bar = GtkBox::new(Orientation::Horizontal, 6);
    bar.add_css_class("sx-titlebar");

    let logo = build_logo_mark();
    if let Some(pointer) = gtk4::gdk::Cursor::from_name("pointer", None) {
        logo.set_cursor(Some(&pointer));
    }
    logo.set_tooltip_text(Some("Credits"));

    let logo_click = GestureClick::new();
    logo_click.set_button(1);
    let credits_app = app.clone();
    let credits_parent = window.clone();
    let click_holder = Rc::clone(credits_holder);
    logo_click.connect_released(move |_, _, _, _| {
        show_credits_window(&credits_app, &credits_parent, &click_holder);
    });
    logo.add_controller(logo_click);

    let left_box = GtkBox::new(Orientation::Horizontal, 4);
    left_box.set_halign(gtk4::Align::Start);
    left_box.set_hexpand(true);
    left_box.append(&logo);
    left_box.append(status);

    let title_lbl = Label::new(Some("Synapse X"));
    title_lbl.add_css_class("sx-window-title");
    title_lbl.set_halign(gtk4::Align::Center);
    title_lbl.set_hexpand(true);

    let min_btn = Button::with_label("_");
    min_btn.add_css_class("sx-win-btn");
    let win_min = window.clone();
    min_btn.connect_clicked(move |_| {
        win_min.minimize();
    });

    let close_btn = Button::with_label("X");
    close_btn.add_css_class("sx-win-btn");
    let win_close = window.clone();
    close_btn.connect_clicked(move |_| {
        win_close.close();
    });

    let right_box = GtkBox::new(Orientation::Horizontal, 2);
    right_box.set_halign(gtk4::Align::End);
    right_box.set_hexpand(true);
    right_box.append(&min_btn);
    right_box.append(&close_btn);

    bar.append(&left_box);
    bar.append(&title_lbl);
    bar.append(&right_box);

    let drag_gesture = GestureDrag::new();
    drag_gesture.set_button(1);
    let win_drag = window.clone();
    let logo_ref = logo.clone();
    let min_btn_ref = min_btn.clone();
    let close_btn_ref = close_btn.clone();
    drag_gesture.connect_drag_begin(move |gesture, start_x, start_y| {
        if let Some(hit) = win_drag.pick(start_x, start_y, gtk4::PickFlags::DEFAULT) {
            if hit.is_ancestor(&logo_ref)
                || hit == *logo_ref.upcast_ref::<gtk4::Widget>()
                || hit.is_ancestor(&min_btn_ref)
                || hit == *min_btn_ref.upcast_ref::<gtk4::Widget>()
                || hit.is_ancestor(&close_btn_ref)
                || hit == *close_btn_ref.upcast_ref::<gtk4::Widget>()
                {
                    gesture.set_state(EventSequenceState::Denied);
                    return;
                }
        }

        if let Some(surface) = win_drag.native().and_then(|n| n.surface()) {
            if let Ok(toplevel) = surface.downcast::<gtk4::gdk::Toplevel>() {
                if let Some(device) = gesture.device() {
                    let timestamp = gesture.current_event_time();
                    toplevel.begin_move(&device, 1, start_x, start_y, timestamp);
                }
            }
        }
    });
    bar.add_controller(drag_gesture);

    bar
}

fn close_tab_at(state: &Rc<RefCell<AppState>>, editor_view: &View, idx: usize) {
    let mut s = state.borrow_mut();
    if idx >= s.tabs.len() {
        return;
    }

    if s.tabs.len() > 1 {
        s.tabs.remove(idx);
        if s.active_idx > idx {
            s.active_idx -= 1;
        } else if s.active_idx >= s.tabs.len() {
            s.active_idx = s.tabs.len() - 1;
        }
        let buf = s.tabs[s.active_idx].buffer.clone();
        editor_view.set_buffer(Some(&buf));
    } else {
        let scheme = load_dark_scheme();
        let fresh_buf = create_lua_buffer(scheme.as_ref(), "");
        s.tabs[0] = ScriptTab {
            title: "Script".to_string(),
            buffer: fresh_buf.clone(),
        };
        s.active_idx = 0;
        editor_view.set_buffer(Some(&fresh_buf));
    }
}

fn rebuild_tabbar<F>(
    tabbar: &GtkBox,
    state: &Rc<RefCell<AppState>>,
    editor_view: &View,
    on_change: F,
) where
F: Fn() + Clone + 'static,
{
    while let Some(child) = tabbar.first_child() {
        tabbar.remove(&child);
    }

    let (titles, active_idx) = {
        let s = state.borrow();
        let names: Vec<String> = s.tabs.iter().map(|t| t.title.clone()).collect();
        (names, s.active_idx)
    };

    for (idx, title) in titles.iter().enumerate() {
        let tab_box = GtkBox::new(Orientation::Horizontal, 4);
        tab_box.set_valign(gtk4::Align::Fill);
        tab_box.add_css_class("sx-tab");
        if idx == active_idx {
            tab_box.add_css_class("sx-tab-active");
        }

        let title_lbl = Label::new(Some(title));
        title_lbl.add_css_class("sx-tab-label");
        title_lbl.set_valign(gtk4::Align::Center);

        let close_btn = Button::with_label("×");
        close_btn.add_css_class("sx-tab-close");
        close_btn.set_valign(gtk4::Align::Center);

        tab_box.append(&title_lbl);
        tab_box.append(&close_btn);

        let select_click = GestureClick::new();
        select_click.set_button(1);
        let st_select = Rc::clone(state);
        let view_select = editor_view.clone();
        let cb_select = on_change.clone();
        select_click.connect_released(move |_, _, _, _| {
            {
                let mut s = st_select.borrow_mut();
                if idx < s.tabs.len() {
                    s.active_idx = idx;
                    view_select.set_buffer(Some(&s.tabs[idx].buffer));
                }
            }
            cb_select();
        });
        tab_box.add_controller(select_click);

        let st_close = Rc::clone(state);
        let view_close = editor_view.clone();
        let cb_close = on_change.clone();
        close_btn.connect_clicked(move |_| {
            close_tab_at(&st_close, &view_close, idx);
            cb_close();
        });

        tabbar.append(&tab_box);
    }

    let add_btn = Button::with_label("+");
    add_btn.add_css_class("sx-add-tab-btn");
    let st_add = Rc::clone(state);
    let view_add = editor_view.clone();
    let cb_add = on_change;
    add_btn.connect_clicked(move |_| {
        {
            let mut s = st_add.borrow_mut();
            let scheme = load_dark_scheme();
            let title = format!("Script {}", s.next_script_num);
            s.next_script_num += 1;
            let buf = create_lua_buffer(scheme.as_ref(), "");
            s.tabs.push(ScriptTab {
                title,
                buffer: buf.clone(),
            });
            s.active_idx = s.tabs.len() - 1;
            view_add.set_buffer(Some(&buf));
        }
        cb_add();
    });

    tabbar.append(&add_btn);
}

fn send_execute(state: &Rc<RefCell<AppState>>) {
    let (source, script_id, session) = {
        let s = state.borrow();
        let Some(tab) = s.tabs.get(s.active_idx) else {
            return;
        };
        let text = tab
            .buffer
            .text(&tab.buffer.start_iter(), &tab.buffer.end_iter(), false);
        (text.to_string(), s.script_id, s.session)
    };
    state.borrow_mut().script_id = script_id.wrapping_add(1);
    state
        .borrow()
        .client
        .execute(script_id, session, SCRIPT_NAME, source);
}

fn load_script_into_tab(
    state: &Rc<RefCell<AppState>>,
    editor_view: &View,
    title: &str,
    source: &str,
) {
    let scheme = load_dark_scheme();
    let buffer = create_lua_buffer(scheme.as_ref(), source);
    let mut s = state.borrow_mut();
    let tab_title = if title.trim().is_empty() {
        format!("Script {}", s.next_script_num)
    } else {
        title.to_string()
    };
    s.next_script_num += 1;
    s.tabs.push(ScriptTab {
        title: tab_title,
        buffer: buffer.clone(),
    });
    s.active_idx = s.tabs.len() - 1;
    editor_view.set_buffer(Some(&buffer));
}

fn load_file_into_tab(
    state: &Rc<RefCell<AppState>>,
    editor_view: &View,
    name: &str,
    path: &std::path::Path,
) {
    match scripts::read_script(path) {
        Ok(source) => load_script_into_tab(state, editor_view, name, &source),
        Err(err) => eprintln!("[relapse-ui] could not read {}: {err}", path.display()),
    }
}

fn refresh_sidebar_scripts(
    list: &ListBox,
    state: &Rc<RefCell<AppState>>,
    editor_view: &View,
    tabbar: &GtkBox,
    folder_label: &Label,
) {
    let folder = scripts::scripts_dir();
    folder_label.set_label(&format!("Scripts: {}", folder.display()));
    folder_label.set_tooltip_text(Some(&folder.display().to_string()));

    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    let files = scripts::list_scripts();
    eprintln!(
        "[relapse-ui] refreshed scripts folder: {} ({} found)",
        folder.display(),
        files.len()
    );

    for file in files {
        let row = gtk4::ListBoxRow::new();
        let label = Label::new(Some(&file.name));
        label.add_css_class("sx-sidebar-script");
        label.set_halign(gtk4::Align::Start);
        label.set_hexpand(true);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        row.set_child(Some(&label));
        row.set_tooltip_text(Some(&file.display));

        let open_state = Rc::clone(state);
        let open_view = editor_view.clone();
        let open_tabbar = tabbar.clone();
        let click = GestureClick::new();
        click.set_button(1);
        click.connect_released(move |_, _, _, _| {
            load_file_into_tab(&open_state, &open_view, &file.name, &file.path);
            redraw_tabs(&open_tabbar, &open_state, &open_view);
        });
        row.add_controller(click);
        list.append(&row);
    }
}

fn render_hub_results(grid: &gtk4::FlowBox, scripts: &[script_hub::HubScript]) {
    while let Some(child) = grid.first_child() {
        grid.remove(&child);
    }

    for script in scripts {
        let card = gtk4::FlowBoxChild::new();
        let card_box = GtkBox::new(Orientation::Vertical, 6);
        card_box.add_css_class("sx-hub-row-box");

        let thumb = gtk4::Picture::new();
        thumb.add_css_class("sx-hub-thumb");
        thumb.set_size_request(160, 90);
        thumb.set_content_fit(gtk4::ContentFit::Cover);
        if let Some(bytes) = &script.thumbnail {
            let glib_bytes = gtk4::glib::Bytes::from(bytes.as_slice());
            match gtk4::gdk::Texture::from_bytes(&glib_bytes) {
                Ok(texture) => thumb.set_paintable(Some(&texture)),
                Err(_) => thumb.set_paintable(None::<&gtk4::gdk::Texture>),
            }
        }
        card_box.append(&thumb);

        let details = GtkBox::new(Orientation::Vertical, 2);
        details.set_hexpand(true);

        let top = GtkBox::new(Orientation::Horizontal, 6);
        let title = Label::new(Some(&script.title));
        title.add_css_class("sx-hub-row-title");
        title.set_halign(gtk4::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        top.append(&title);

        if script.key_system {
            let badge = Label::new(Some("KEY"));
            badge.add_css_class("sx-hub-badge");
            top.append(&badge);
        }
        if script.paid {
            let badge = Label::new(Some("PAID"));
            badge.add_css_class("sx-hub-badge");
            top.append(&badge);
        }
        details.append(&top);

        let author = Label::new(Some(&format!(
            "by {}",
            if script.creator.is_empty() {
                "unknown"
            } else {
                &script.creator
            }
        )));
        author.add_css_class("sx-hub-row-meta");
        author.set_halign(gtk4::Align::Start);
        author.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        details.append(&author);

        let games = Label::new(Some(&format!(
            "For: {}",
            if script.game.is_empty() {
                "Universal"
            } else {
                &script.game
            }
        )));
        games.add_css_class("sx-hub-row-meta");
        games.set_halign(gtk4::Align::Start);
        games.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        details.append(&games);

        let stats = Label::new(Some(&format!(
            "{} views · {}/{} likes/dislikes",
            script.views, script.likes, script.dislikes
        )));
        stats.add_css_class("sx-hub-row-stats");
        stats.set_halign(gtk4::Align::Start);
        stats.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        details.append(&stats);

        card_box.append(&details);
        card.set_child(Some(&card_box));
        let mut tooltip = format!("rscripts id: {}", script.id);
        if !script.description.is_empty() {
            tooltip.push_str(&format!("\n\n{}", script.description));
        }
        card.set_tooltip_text(Some(&tooltip));
        grid.append(&card);
    }
}

fn build_script_hub_window(
    app: &Application,
    parent: &ApplicationWindow,
    hub: &script_hub::Client,
    holder: &Rc<RefCell<Option<gtk4::Window>>>,
) -> gtk4::Window {
    let window = gtk4::Window::builder()
        .application(app)
        .title("Script Hub - rscripts.net")
        .default_width(760)
        .default_height(540)
        .decorated(false)
        .transient_for(parent)
        .build();
    window.add_css_class("sx-hub-window");

    let root = GtkBox::new(Orientation::Vertical, 0);

    let header = GtkBox::new(Orientation::Horizontal, 6);
    header.add_css_class("sx-hub-header");
    let heading = Label::new(Some("Script Hub"));
    heading.add_css_class("sx-hub-title");
    let search = gtk4::Entry::new();
    search.set_placeholder_text(Some("Search scripts..."));
    search.set_hexpand(true);
    let search_btn = Button::with_label("Search");
    search_btn.add_css_class("sx-action-btn");
    let trending_btn = Button::with_label("Trending");
    trending_btn.add_css_class("sx-action-btn");
    header.append(&heading);
    header.append(&search);
    header.append(&search_btn);
    header.append(&trending_btn);

    let hub_drag = GestureDrag::new();
    hub_drag.set_button(1);
    let drag_window = window.clone();
    let drag_header = header.clone();
    let drag_search = search.clone();
    let drag_search_btn = search_btn.clone();
    let drag_trending_btn = trending_btn.clone();
    hub_drag.connect_drag_begin(move |gesture, start_x, start_y| {
        if let Some(hit) = drag_header.pick(start_x, start_y, gtk4::PickFlags::DEFAULT) {
            if hit.is_ancestor(&drag_search)
                || hit == *drag_search.upcast_ref::<gtk4::Widget>()
                || hit.is_ancestor(&drag_search_btn)
                || hit == *drag_search_btn.upcast_ref::<gtk4::Widget>()
                || hit.is_ancestor(&drag_trending_btn)
                || hit == *drag_trending_btn.upcast_ref::<gtk4::Widget>()
            {
                gesture.set_state(EventSequenceState::Denied);
                return;
            }
        }

        if let Some(surface) = drag_window.native().and_then(|native| native.surface()) {
            if let Ok(toplevel) = surface.downcast::<gtk4::gdk::Toplevel>() {
                if let Some(device) = gesture.device() {
                    let timestamp = gesture.current_event_time();
                    toplevel.begin_move(&device, 1, start_x, start_y, timestamp);
                }
            }
        }
    });
    header.add_controller(hub_drag);

    let list = gtk4::FlowBox::new();
    list.add_css_class("sx-hub-grid");
    list.set_selection_mode(gtk4::SelectionMode::Single);
    list.set_orientation(Orientation::Horizontal);
    list.set_min_children_per_line(2);
    list.set_max_children_per_line(4);
    list.set_column_spacing(8);
    list.set_row_spacing(8);
    list.set_homogeneous(false);

    let scroller = ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&list));

    let footer = GtkBox::new(Orientation::Horizontal, 6);
    footer.add_css_class("sx-hub-footer");
    let status = Label::new(Some("Loading trending scripts..."));
    status.add_css_class("sx-hub-status");
    status.set_hexpand(true);
    status.set_halign(gtk4::Align::Start);
    let load_btn = Button::with_label("Load into new tab");
    load_btn.add_css_class("sx-action-btn");
    let close_btn = Button::with_label("Close");
    close_btn.add_css_class("sx-action-btn");
    footer.append(&status);
    footer.append(&load_btn);
    footer.append(&close_btn);

    root.append(&header);
    root.append(&scroller);
    root.append(&footer);
    window.set_child(Some(&root));

    let results: Rc<RefCell<Vec<script_hub::HubScript>>> = Rc::new(RefCell::new(Vec::new()));
    let selected: Rc<RefCell<Option<usize>>> = Rc::new(RefCell::new(None));

    let sel_results = Rc::clone(&results);
    let sel_index = Rc::clone(&selected);
    list.connect_selected_children_changed(move |grid| {
        *sel_index.borrow_mut() = grid
            .selected_children()
            .first()
            .map(|child| child.index() as usize);
        let index = sel_index.borrow().as_ref().copied();
        if let (Some(index), items) = (index, sel_results.borrow()) {
            if let Some(script) = items.get(index) {
                eprintln!(
                    "[relapse-ui] hub selected: {} ({})",
                    script.title, script.slug
                );
            }
        }
    });

    let run_search: Rc<dyn Fn()> = Rc::new({
        let search_hub = hub.clone();
        let search_status = status.clone();
        let search_entry = search.clone();
        move || {
            let query = search_entry.text().to_string();
            if query.trim().is_empty() {
                search_hub.trending();
                search_status.set_label("Loading trending scripts...");
            } else {
                search_hub.search(&query);
                search_status.set_label(&format!("Searching for \"{query}\"..."));
            }
        }
    });

    let search_activate = Rc::clone(&run_search);
    search.connect_activate(move |_| search_activate());
    let search_click = Rc::clone(&run_search);
    search_btn.connect_clicked(move |_| search_click());

    let trend_hub = hub.clone();
    let trend_status = status.clone();
    trending_btn.connect_clicked(move |_| {
        trend_hub.trending();
        trend_status.set_label("Loading trending scripts...");
    });

    let load_hub = hub.clone();
    let load_results = Rc::clone(&results);
    let load_index = Rc::clone(&selected);
    let load_status = status.clone();
    load_btn.connect_clicked(move |_| {
        let slug = load_index
            .borrow()
            .as_ref()
            .and_then(|index| load_results.borrow().get(*index).map(|s| s.slug.clone()));
        match slug {
            Some(slug) => {
                load_status.set_label("Loading script...");
                load_hub.load(&slug);
            }
            None => load_status.set_label("Select a script first"),
        }
    });

    let win_close = window.clone();
    close_btn.connect_clicked(move |_| win_close.close());

    let poll_hub = hub.clone();
    let poll_app = app.clone();
    let poll_list = list.clone();
    let poll_status = status.clone();
    let poll_results = Rc::clone(&results);
    let poll_index = Rc::clone(&selected);
    let poll_source = Rc::new(RefCell::new(Some(
        gtk4::glib::timeout_add_local(Duration::from_millis(80), move || {
        while let Some(event) = poll_hub.try_recv() {
            match event {
                script_hub::Event::Results(scripts) => {
                    *poll_index.borrow_mut() = None;
                    *poll_results.borrow_mut() = scripts.clone();
                    render_hub_results(&poll_list, &scripts);
                    poll_status.set_label(&format!("{} scripts found", scripts.len()));
                    eprintln!("[relapse-ui] script hub: {} scripts", scripts.len());
                }
                script_hub::Event::Loaded { title, source, .. } => {
                    let payload = gtk4::glib::Variant::tuple_from_iter([
                        title.to_variant(),
                        source.to_variant(),
                    ]);
                    poll_app.activate_action("load-script", Some(&payload));
                    poll_status.set_label(&format!("Loaded \"{title}\" into a new tab"));
                    eprintln!("[relapse-ui] script hub loaded: {title}");
                }
                script_hub::Event::Error(detail) => {
                    poll_status.set_label(&format!("Error: {detail}"));
                }
            }
        }
        gtk4::glib::ControlFlow::Continue
    }))));

    let close_source = Rc::clone(&poll_source);
    let close_holder = Rc::clone(holder);
    window.connect_close_request(move |_| {
        if let Some(id) = close_source.borrow_mut().take() {
            id.remove();
        }
        *close_holder.borrow_mut() = None;
        gtk4::glib::Propagation::Proceed
    });

    hub.trending();
    window
}

fn launch_relapse_launcher() {
    use std::path::Path;
    use std::process::Command;

    let script = Path::new("/home/emir/Downloads/relapse-launch-gui.sh");
    let mut command = Command::new(script);
    command.current_dir("/home/emir/Downloads");
    // The AppImage sets these for its own bundled libraries. The Relapse
    // launcher refuses an inherited LD_LIBRARY_PATH, so start it with a clean
    // environment and let it use the system libraries instead.
    for key in [
        "LD_LIBRARY_PATH",
        "LD_PRELOAD",
        "APPDIR",
        "APPIMAGE",
        "ARGV0",
    ] {
        command.env_remove(key);
    }
    match command.spawn() {
        Ok(child) => eprintln!(
            "[relapse-ui] launched Relapse launcher: {} (pid {})",
            script.display(),
            child.id()
        ),
        Err(err) => eprintln!("[relapse-ui] could not launch {}: {err}", script.display()),
    }
}

fn build_bottom_toolbar(
    state: &Rc<RefCell<AppState>>,
    open_hub: &Rc<dyn Fn()>,
    window: &ApplicationWindow,
    editor_view: &View,
    tabbar: &GtkBox,
) -> GtkBox {
    let bar = GtkBox::new(Orientation::Horizontal, 6);
    bar.add_css_class("sx-bottombar");

    let left_group = GtkBox::new(Orientation::Horizontal, 4);
    left_group.set_halign(gtk4::Align::Start);
    left_group.set_hexpand(true);

    let right_group = GtkBox::new(Orientation::Horizontal, 4);
    right_group.set_halign(gtk4::Align::End);

    let execute_btn = Button::with_label("Execute");
    execute_btn.add_css_class("sx-action-btn");
    let exec_state = Rc::clone(state);
    execute_btn.connect_clicked(move |_| send_execute(&exec_state));
    left_group.append(&execute_btn);

    for label_text in ["Clear", "Open File", "Execute File", "Save File", "Options"] {
        let btn = Button::with_label(label_text);
        btn.add_css_class("sx-action-btn");
        let st = Rc::clone(state);
        let parent = window.clone();
        let view = editor_view.clone();
        let tb = tabbar.clone();
        btn.connect_clicked(move |_| match label_text {
            "Clear" => {
                let s = st.borrow();
                if let Some(tab) = s.tabs.get(s.active_idx) {
                    tab.buffer.set_text("");
                }
            }
            "Open File" => {
                let filter = gtk4::FileFilter::new();
                filter.set_name(Some("Lua scripts"));
                filter.add_pattern("*.lua");
                filter.add_pattern("*.luau");
                let dialog = gtk4::FileDialog::new();
                dialog.set_title("Open script");
                dialog.set_initial_folder(Some(&gtk4::gio::File::for_path(
                    scripts::scripts_dir(),
                )));
                dialog.set_default_filter(Some(&filter));

                let open_state = Rc::clone(&st);
                let open_view = view.clone();
                let open_tabbar = tb.clone();
                dialog.open(
                    Some(&parent),
                    None::<&gtk4::gio::Cancellable>,
                    move |result| match result {
                        Ok(file) => {
                            if let Some(path) = file.path() {
                                let name = path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "Script".to_string());
                                load_file_into_tab(&open_state, &open_view, &name, &path);
                                redraw_tabs(&open_tabbar, &open_state, &open_view);
                            }
                        }
                        Err(err)
                            if err.kind::<gtk4::gio::IOErrorEnum>()
                                == Some(gtk4::gio::IOErrorEnum::Cancelled) => {}
                        Err(err) => eprintln!("[relapse-ui] open failed: {err}"),
                    },
                );
            }
            "Save File" => {
                let filter = gtk4::FileFilter::new();
                filter.set_name(Some("Lua scripts"));
                filter.add_pattern("*.lua");
                filter.add_pattern("*.luau");
                let dialog = gtk4::FileDialog::new();
                dialog.set_title("Save script");
                dialog.set_initial_folder(Some(&gtk4::gio::File::for_path(
                    scripts::scripts_dir(),
                )));
                dialog.set_initial_name(Some("script.lua"));
                dialog.set_default_filter(Some(&filter));

                let save_state = Rc::clone(&st);
                dialog.save(
                    Some(&parent),
                    None::<&gtk4::gio::Cancellable>,
                    move |result| match result {
                        Ok(file) => {
                            if let Some(path) = file.path() {
                                let source = {
                                    let s = save_state.borrow();
                                    s.tabs
                                        .get(s.active_idx)
                                        .map(|tab| {
                                            tab.buffer
                                                .text(
                                                    &tab.buffer.start_iter(),
                                                    &tab.buffer.end_iter(),
                                                    false,
                                                )
                                                .to_string()
                                        })
                                        .unwrap_or_default()
                                };
                                if let Err(err) = std::fs::write(&path, source) {
                                    eprintln!("[relapse-ui] save failed: {err}");
                                }
                            }
                        }
                        Err(err)
                            if err.kind::<gtk4::gio::IOErrorEnum>()
                                == Some(gtk4::gio::IOErrorEnum::Cancelled) => {}
                        Err(err) => eprintln!("[relapse-ui] save failed: {err}"),
                    },
                );
            }
            _ => {}
        });
        left_group.append(&btn);
    }

    let launch_btn = Button::with_label("Launch");
    launch_btn.add_css_class("sx-action-btn");
    let launch_state = Rc::clone(state);
    launch_btn.connect_clicked(move |_| {
        launch_relapse_launcher();
        launch_state.borrow().client.reconnect();
    });
    right_group.append(&launch_btn);

    let hub_btn = Button::with_label("Script Hub");
    hub_btn.add_css_class("sx-action-btn");
    let open_hub_click = Rc::clone(open_hub);
    hub_btn.connect_clicked(move |_| open_hub_click());
    right_group.append(&hub_btn);

    bar.append(&left_group);
    bar.append(&right_group);
    bar
}

fn redraw_tabs(tb: &GtkBox, st: &Rc<RefCell<AppState>>, vw: &View) {
    let tb_c = tb.clone();
    let st_c = Rc::clone(st);
    let vw_c = vw.clone();
    rebuild_tabbar(tb, st, vw, move || {
        redraw_tabs(&tb_c, &st_c, &vw_c);
    });
}

fn set_status(label: &Label, text: &str, class: &str) {
    label.set_label(text);
    label.remove_css_class("online");
    label.remove_css_class("waiting");
    label.remove_css_class("offline");
    label.add_css_class(class);
}

fn build_ui(app: &Application) {
    let scheme = load_dark_scheme();
    let initial_buffer = create_lua_buffer(scheme.as_ref(), "");
    let editor_view = create_editor_view(&initial_buffer);

    let client = Client::start();
    let hub = script_hub::Client::start();
    let state = Rc::new(RefCell::new(AppState {
        tabs: vec![ScriptTab {
            title: "Script".to_string(),
            buffer: initial_buffer,
        }],
        active_idx: 0,
        next_script_num: 2,
        client: client.clone(),
        session: 0,
        script_id: 1,
        ready: false,
    }));

    let execute_action = gtk4::gio::SimpleAction::new("execute", None);
    let action_state = Rc::clone(&state);
    execute_action.connect_activate(move |_, _| send_execute(&action_state));
    app.add_action(&execute_action);

    let window = ApplicationWindow::builder()
    .application(app)
    .title("Synapse X")
    .default_width(820)
    .default_height(430)
    .decorated(false)
    .build();

    let credits_holder: Rc<RefCell<Option<gtk4::Window>>> = Rc::new(RefCell::new(None));
    let credits_action = gtk4::gio::SimpleAction::new("open-credits", None);
    let credits_app = app.clone();
    let credits_window = window.clone();
    let credits_action_holder = Rc::clone(&credits_holder);
    credits_action.connect_activate(move |_, _| {
        show_credits_window(&credits_app, &credits_window, &credits_action_holder);
    });
    app.add_action(&credits_action);

    let root = GtkBox::new(Orientation::Vertical, 0);

    let status_label = Label::new(Some("Offline"));
    status_label.add_css_class("sx-status");
    status_label.add_css_class("offline");
    status_label.set_tooltip_text(Some(&format!("Relapse backend: {}", socket_path())));

    let titlebar = build_titlebar(app, &window, &status_label, &credits_holder);
    root.append(&titlebar);

    let tabbar = GtkBox::new(Orientation::Horizontal, 0);
    tabbar.add_css_class("sx-tabbar");
    root.append(&tabbar);

    let load_param_type = gtk4::glib::VariantTy::new("(ss)").ok();
    let load_action = gtk4::gio::SimpleAction::new("load-script", load_param_type);
    let load_state = Rc::clone(&state);
    let load_view = editor_view.clone();
    let load_tabbar = tabbar.clone();
    load_action.connect_activate(move |_, parameter| {
        let Some(payload) = parameter else {
            return;
        };
        let title = payload.child_value(0).str().unwrap_or("").to_string();
        let source = payload.child_value(1).str().unwrap_or("").to_string();
        load_script_into_tab(&load_state, &load_view, &title, &source);
        redraw_tabs(&load_tabbar, &load_state, &load_view);
    });
    app.add_action(&load_action);

    let paned = Paned::new(Orientation::Horizontal);
    paned.set_vexpand(true);
    paned.set_hexpand(true);
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);

    let scroller = ScrolledWindow::new();
    scroller.add_css_class("sx-editor-scroll");
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&editor_view));

    let sidebar = GtkBox::new(Orientation::Vertical, 0);
    sidebar.add_css_class("sx-sidebar");
    sidebar.set_width_request(220);

    let folder_header = GtkBox::new(Orientation::Horizontal, 2);
    folder_header.add_css_class("sx-sidebar-header");
    let folder_label = Label::new(None);
    folder_label.add_css_class("sx-sidebar-placeholder");
    folder_label.set_halign(gtk4::Align::Start);
    folder_label.set_hexpand(true);
    folder_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    let refresh_btn = Button::with_label("↻");
    refresh_btn.add_css_class("sx-win-btn");
    refresh_btn.set_tooltip_text(Some("Refresh scripts"));
    folder_header.append(&folder_label);
    folder_header.append(&refresh_btn);
    sidebar.append(&folder_header);

    let script_list = ListBox::new();
    script_list.add_css_class("sx-sidebar-list");
    script_list.set_vexpand(true);
    sidebar.append(&script_list);

    let refresh_local_scripts: Rc<dyn Fn()> = Rc::new({
        let refresh_list = script_list.clone();
        let refresh_state = Rc::clone(&state);
        let refresh_view = editor_view.clone();
        let refresh_tabbar = tabbar.clone();
        let refresh_label = folder_label.clone();
        move || {
            refresh_sidebar_scripts(
                &refresh_list,
                &refresh_state,
                &refresh_view,
                &refresh_tabbar,
                &refresh_label,
            );
        }
    });

    refresh_btn.connect_clicked({
        let refresh = Rc::clone(&refresh_local_scripts);
        move |_| refresh.as_ref()()
    });

    let refresh_action = gtk4::gio::SimpleAction::new("refresh-scripts", None);
    let refresh_action_fn = Rc::clone(&refresh_local_scripts);
    refresh_action.connect_activate(move |_, _| refresh_action_fn.as_ref()());
    app.add_action(&refresh_action);

    refresh_local_scripts.as_ref()();

    paned.set_start_child(Some(&scroller));
    paned.set_end_child(Some(&sidebar));
    paned.set_position(655);

    root.append(&paned);

    let hub_window: Rc<RefCell<Option<gtk4::Window>>> = Rc::new(RefCell::new(None));
    let open_hub: Rc<dyn Fn()> = Rc::new({
        let hub_app = app.clone();
        let hub_parent = window.clone();
        let hub_client = hub.clone();
        let holder = Rc::clone(&hub_window);
        move || {
            {
                let existing = holder.borrow();
                if let Some(win) = existing.as_ref() {
                    win.present();
                    return;
                }
            }
            let win = build_script_hub_window(&hub_app, &hub_parent, &hub_client, &holder);
            win.present();
            *holder.borrow_mut() = Some(win);
        }
    });

    let hub_action = gtk4::gio::SimpleAction::new("open-hub", None);
    let open_hub_action = Rc::clone(&open_hub);
    hub_action.connect_activate(move |_, _| open_hub_action());
    app.add_action(&hub_action);

    let bottom_bar = build_bottom_toolbar(&state, &open_hub, &window, &editor_view, &tabbar);
    root.append(&bottom_bar);

    redraw_tabs(&tabbar, &state, &editor_view);

    let key_ctrl = EventControllerKey::new();
    let win_esc = window.clone();
    key_ctrl.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            win_esc.close();
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    });
    window.add_controller(key_ctrl);

    let poll_state = Rc::clone(&state);
    let poll_status = status_label.clone();
    let poll_client = client.clone();
    gtk4::glib::timeout_add_local(Duration::from_millis(60), move || {
        while let Some(event) = poll_client.try_recv() {
            match event {
                Event::Connected { max_message_bytes } => {
                    set_status(&poll_status, "Connected", "waiting");
                    eprintln!("[relapse-ui] channel ready, max frame {max_message_bytes} bytes");
                }
                Event::Disconnected { detail } => {
                    poll_state.borrow_mut().ready = false;
                    poll_state.borrow_mut().session = 0;
                    set_status(&poll_status, "Offline", "offline");
                    eprintln!("[relapse-ui] backend offline: {detail}");
                }
                Event::Status { ready, session } => {
                    poll_state.borrow_mut().ready = ready;
                    poll_state.borrow_mut().session = session;
                    if ready && session != 0 {
                        set_status(&poll_status, "Attached", "online");
                    } else if ready {
                        set_status(&poll_status, "Ready", "waiting");
                    } else {
                        set_status(&poll_status, "Idle", "waiting");
                    }
                }
                Event::Error { detail } => {
                    eprintln!("[relapse-ui] backend error: {detail}");
                }
                Event::Result {
                    script_id,
                    submitted,
                    detail,
                } => {
                    if submitted {
                        eprintln!("[relapse-ui] frame #{script_id}: {detail}");
                    } else {
                        eprintln!("[relapse-ui] frame #{script_id} failed: {detail}");
                    }
                }
                Event::Log { level, text } => {
                    eprintln!("[relapse-ui] {level}: {text}");
                }
                Event::FrameIn(frame) => eprintln!("[relapse-ui] <- {frame}"),
                Event::FrameOut(frame) => eprintln!("[relapse-ui] -> {frame}"),
                Event::Sent { script_id } => eprintln!("[relapse-ui] frame #{script_id} sent"),
            }
        }
        gtk4::glib::ControlFlow::Continue
    });

    let close_client = client.clone();
    window.connect_close_request(move |_| {
        close_client.shutdown();
        gtk4::glib::Propagation::Proceed
    });

    window.set_child(Some(&root));
    window.present();
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        install_css();
    });
    app.connect_activate(build_ui);
    app.run();
}
