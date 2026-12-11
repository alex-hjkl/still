use super::*;

impl PlayerView {
    pub(super) fn focus_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_library = false;
        window.focus(&self.library_focus, cx);
    }

    pub(super) fn current_row_height(&self) -> f32 {
        match self.library.browser().state().page {
            Page::Artists => ARTIST_ROW_HEIGHT,
            Page::Albums | Page::Artist(_) => ALBUM_ROW_HEIGHT,
            Page::Folder(_) => FOLDER_ROW_HEIGHT,
            _ => SONG_ROW_HEIGHT,
        }
    }

    pub(super) fn current_list_row(&self) -> usize {
        let state = self.library.browser().state();
        library_columns::LibraryRows::new(state).entry_position(state.cursor)
    }

    pub(super) fn reveal_cursor(&self) {
        self.current_scroll()
            .scroll_to_item(self.current_list_row(), ScrollStrategy::Nearest);
    }

    pub(super) fn section_index(&self) -> usize {
        self.library.browser().section().index()
    }

    pub(super) fn switch_section(&mut self, index: usize, cx: &mut Context<Self>) {
        self.library.clear_history();
        self.open_section(Section::from_index(index), cx);
    }

    pub(super) fn open_selected(&mut self, cx: &mut Context<Self>) {
        if self.library.is_loading(cx) {
            return;
        }
        let browser = self.library.browser();
        let Some(entry) = browser.entry_at(browser.state().cursor) else {
            return;
        };
        match entry {
            BrowserEntry::Artist(i) => {
                self.navigate(Page::Artist(browser.state().artists()[i].clone()), true, cx)
            }
            BrowserEntry::Album(i) => {
                self.navigate(Page::Album((&browser.state().albums()[i]).into()), true, cx)
            }
            BrowserEntry::Folder(path) => self.navigate(Page::Folder(path), true, cx),
            BrowserEntry::Song(_) => self.play_row(browser.state().cursor, cx),
        }
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.theme_menu.is_some() {
            return;
        }
        let editing = self.search.focus_handle(cx).is_focused(window);
        let Some(command) = self.keys.command_in_context(&event.keystroke, editing) else {
            return;
        };
        cx.stop_propagation();
        window.prevent_default();
        if self.show_help && !command.available_with_help() {
            self.keys.reset();
            return;
        }
        if self.show_help && matches!(command, Command::Down | Command::Up) {
            self.scroll_help(if command == Command::Down { -40. } else { 40. }, cx);
            return;
        }
        if command == Command::ToggleSidebar {
            self.toggle_sidebar(cx);
            return;
        }
        if editing && command == Command::Escape {
            self.focus_library(window, cx);
            self.interaction.use_keyboard();
            self.update_columns(cx);
            cx.notify();
            return;
        }
        use Command::*;
        let count = self.library.browser().entry_count();
        let viewport_height = f32::from(
            self.current_scroll()
                .0
                .borrow()
                .base_handle
                .bounds()
                .size
                .height,
        );
        let row_height = self.current_row_height();
        let page = page_items(viewport_height, row_height);
        self.interaction.use_keyboard();
        match command {
            Down => self.library.set_cursor(moved_cursor(
                self.library.browser().state().cursor,
                1,
                count,
            )),
            Up => self.library.set_cursor(moved_cursor(
                self.library.browser().state().cursor,
                -1,
                count,
            )),
            Back => self.back(cx),
            Open => self.open_selected(cx),
            PlaySelection => self.play_selection(cx),
            First => self.library.set_cursor(0),
            Last => self.library.set_cursor(count.saturating_sub(1)),
            HalfDown | HalfUp | PageDown | PageUp => {
                let step = if matches!(command, HalfDown | HalfUp) {
                    (page / 2).max(1)
                } else {
                    page
                };
                let delta = if matches!(command, HalfUp | PageUp) {
                    -(step as isize)
                } else {
                    step as isize
                };
                self.library.set_cursor(moved_cursor(
                    self.library.browser().state().cursor,
                    delta,
                    count,
                ));
            }
            FocusSearch => {
                self.show_help = false;
                window.focus(&self.search.focus_handle(cx), cx);
            }
            Escape => {
                if self.show_help {
                    self.show_help = false;
                } else if matches!(self.library.browser().state().page, Page::Search(_)) {
                    self.back(cx);
                } else {
                    self.transport.dismiss_failure();
                    self.library.dismiss_failure();
                    self.collections
                        .update(cx, |collections, _| collections.dismiss_failure());
                    self.likes.update(cx, |likes, _| likes.dismiss_failures());
                    self.connection
                        .update(cx, |connection, _| connection.dismiss_failure());
                }
                self.focus_library(window, cx);
            }
            Toggle => {
                if self.transport.queue().current().is_some() {
                    self.toggle(cx);
                } else if !self.show_help {
                    self.open_selected(cx);
                }
            }
            Shuffle => self.toggle_shuffle(cx),
            Next => self.next(cx),
            Previous => self.previous(cx),
            Like | LikeCurrent => {
                let song = self.transport.queue().current().cloned().or_else(|| {
                    if command == Like && !self.show_help && !self.library.is_loading(cx) {
                        let browser = self.library.browser();
                        browser
                            .entry_at(browser.state().cursor)
                            .and_then(|entry| self.entry_song(&entry))
                            .cloned()
                    } else {
                        None
                    }
                });
                if let Some(song) = song {
                    self.toggle_like(song, cx);
                }
            }
            Seek(delta) => self.transport.seek_relative(delta),
            Volume(delta) => self.adjust_volume(delta, cx),
            Section(index) => self.switch_section(index, cx),
            Cycle(delta) => self.switch_section(
                (self.section_index() as i32 + delta)
                    .rem_euclid(crate::navigation::Section::ALL.len() as i32)
                    as usize,
                cx,
            ),
            Help => self.show_help = !self.show_help,
            Refresh => {
                if !self.library.is_loading(cx) {
                    if matches!(self.library.browser().state().page, Page::Folder(_)) {
                        self.refresh_folders(cx);
                    } else {
                        self.library.refresh(cx);
                        self.navigation_changed(cx);
                    }
                }
            }
            More => self.load_more(cx),
            Prefix | ToggleSidebar => {}
        }
        if matches!(
            command,
            Down | Up | First | Last | HalfDown | HalfUp | PageDown | PageUp
        ) {
            self.update_columns(cx);
        }
        cx.notify();
    }

    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.update_settings(|value| value.sidebar_compact = !value.sidebar_compact, cx);
        cx.notify();
    }
}
