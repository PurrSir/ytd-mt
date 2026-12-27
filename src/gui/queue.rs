use super::*;

/// `12 MB / 1.1 GB`, with `~` when the total is yt-dlp's estimate.
fn size_text(snapshot: &JobSnapshot) -> Option<String> {
    let downloaded = snapshot.downloaded.load(Ordering::Relaxed);
    let total = snapshot.total.load(Ordering::Relaxed);
    if total > 0 {
        let approx = if snapshot.estimated.load(Ordering::Relaxed) {
            "~"
        } else {
            ""
        };
        Some(format!(
            "{} / {approx}{}",
            format_size(downloaded),
            format_size(total)
        ))
    } else if downloaded > 0 {
        Some(format_size(downloaded))
    } else {
        None
    }
}

/// `1 connection`, `4 connections`.
fn plural(count: u32, what: &str) -> String {
    if count == 1 {
        format!("1 {what}")
    } else {
        format!("{count} {what}s")
    }
}

/// Running rows are dimmer; finished rows light up.
fn row_accent(palette: Theme, settled: bool) -> Color32 {
    if settled {
        palette.fg
    } else {
        mix_rgb(palette.fg, palette.dim, 0.65)
    }
}

enum RowAction {
    TogglePause(u64),
    Stop(u64),
    Restart(u64),
    Remove(u64),
    Open(PathBuf),
}

/// The search field above the queue: label, a bordered field that lights up
/// on hover or focus, Esc clears it.
fn search_row(ui: &mut egui::Ui, palette: Theme, query: &mut String, id_salt: &str, hint: &str) {
    const SEARCH_H: f32 = 28.0;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), SEARCH_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            glass_label(ui, "search", 12.0, palette.dim);
            let search_id = ui.make_persistent_id(id_salt);
            let focused = ui.memory(|memory| memory.has_focus(search_id));
            let field_w = ui.available_width().max(160.0);
            let mut edit = TextEdit::singleline(query)
                .id(search_id)
                .font(FontId::new(14.0, FontFamily::Monospace))
                .desired_width((field_w - 16.0).max(120.0))
                .margin(egui::Margin::symmetric(8, 5));
            if !focused {
                edit = edit.hint_text(RichText::new(hint).color(palette.dim));
            }
            let response = ui.allocate_ui_with_layout(
                egui::vec2(field_w, SEARCH_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    bordered_field(ui, palette);
                    ui.add(edit)
                },
            );
            let field = response.inner;
            if (field.has_focus() || field.lost_focus())
                && ui.input(|input| input.key_pressed(egui::Key::Escape))
            {
                query.clear();
            }
        },
    );
}

/// Kind, link, title, folder, date added or status contains the query.
fn job_matches(job: &Job, query: &str) -> bool {
    let needle = query.trim();
    if needle.is_empty() {
        return true;
    }
    let needle = needle.to_lowercase();
    [
        job.request.kind.label().to_string(),
        job.request.kind.short().to_string(),
        job.request
            .audio_language
            .as_deref()
            .map(crate::langs::name)
            .unwrap_or_default(),
        job.request.url.clone(),
        job.request.title.clone(),
        job.request.dir.display().to_string(),
        job.added.clone(),
        job.snapshot.status(),
    ]
    .iter()
    .any(|field| field.to_lowercase().contains(&needle))
}

fn job_row(ui: &mut egui::Ui, job: &Job, palette: Theme, alt: bool) -> Option<RowAction> {
    let snap = &job.snapshot;
    let status = snap.status();
    let finished = snap.is_finished();
    let paused = snap.is_paused();
    let done = finished && status == progress::DONE;
    let failed = finished && status == progress::FAILED;
    let mut action = None;
    egui::Frame::NONE
        .fill(card_fill(if alt { palette.row_alt } else { palette.row }))
        .stroke(Stroke::new(1.0_f32, palette.dim))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Buttons first, from the right; the kind and title get what is
            // left, so a long title is cut short instead of running under them.
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(&job.added).size(11.0).color(palette.dim));
                    let button = |ui: &mut egui::Ui, text: &str, color: Color32| {
                        ui.add(
                            egui::Button::new(RichText::new(text).size(12.0).color(color)).small(),
                        )
                        .clicked()
                    };
                    if finished {
                        if button(ui, "remove", palette.dim) {
                            action = Some(RowAction::Remove(job.id));
                        }
                        if !done && button(ui, "restart", palette.fg) {
                            action = Some(RowAction::Restart(job.id));
                        }
                        if let (true, Some(path)) = (done, snap.output()) {
                            if button(ui, "open", palette.fg) {
                                action = Some(RowAction::Open(path));
                            }
                        }
                    } else {
                        if button(ui, "stop", palette.fail) {
                            action = Some(RowAction::Stop(job.id));
                        }
                        let label = if paused { "resume" } else { "pause" };
                        if button(ui, label, palette.fg) {
                            action = Some(RowAction::TogglePause(job.id));
                        }
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // `MP3 · English`: the language of the sound queued.
                        let kind = match &job.request.audio_language {
                            Some(code) => format!(
                                "{} · {}",
                                job.request.kind.short(),
                                crate::langs::name(code)
                            ),
                            None => job.request.kind.short().to_string(),
                        };
                        ui.label(RichText::new(kind).size(11.0).color(palette.dim));
                        let folder = snap
                            .output()
                            .and_then(|p| p.parent().map(Path::to_path_buf))
                            .unwrap_or_else(|| job.request.dir.clone());
                        let title = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(&job.request.title)
                                        .color(row_accent(palette, done)),
                                )
                                .truncate()
                                .sense(Sense::click()),
                            )
                            .on_hover_text(format!(
                                "{}\nclick to open the folder",
                                job.request.url
                            ));
                        if title.clicked() {
                            action = Some(RowAction::Open(folder));
                        }
                    });
                });
            });
            let accent = row_accent(palette, finished);
            let fraction = if paused || finished {
                Some(snapshot_fraction(snap).unwrap_or(if done { 1.0 } else { 0.0 }))
            } else {
                snapshot_fraction(snap)
            };
            paint_progress(ui, accent, palette.bg, fraction, None);
            // The stream as aria2c has it: which parts of the file are in.
            if let Some(map) = (!finished).then(|| snap.pieces()).flatten() {
                paint_piece_map(ui, accent, palette.bg, &map);
            }
            let speed = snap.speed.load(Ordering::Relaxed);
            let eta = snap.eta.load(Ordering::Relaxed);
            let mut stats = vec![status.clone()];
            if let Some(size) = size_text(snap) {
                stats.push(size);
            }
            if let (true, Some(note)) = (done, snap.note()) {
                stats.push(note);
            }
            // Speed and time left are measured over the last twenty seconds
            // of the whole job (`meter`), so they agree with each other.
            if !finished && !paused && speed > 1 {
                stats.push(format_speed(speed as f64));
                let eta = (eta != u64::MAX).then(|| Duration::from_secs(eta));
                stats.push(format!("eta ~{}", progress::format_eta_fine(eta)));
            }
            // `4 connections`, or fewer than the setting allows: `1 of 4
            // connections`.
            let connections = snap.connections.load(Ordering::Relaxed);
            let allowed = snap.max_connections.load(Ordering::Relaxed);
            if !finished && connections > 0 {
                if allowed > connections {
                    stats.push(format!("{connections} of {allowed} connections"));
                } else {
                    stats.push(plural(connections, "connection"));
                }
            }
            // Said even when none was needed: that is news too.
            let reconnects = snap.reconnects.load(Ordering::Relaxed);
            if !finished {
                stats.push(if reconnects == 0 {
                    "no reconnects".to_string()
                } else {
                    plural(reconnects, "reconnect")
                });
            }
            ui.label(
                RichText::new(stats.join("  "))
                    .size(12.0)
                    .color(palette.dim),
            );
            // The speed of every connection at work: aria2c names none of
            // them, and their order changes, so they are a list.
            let speeds = snap.connection_speeds();
            if !finished && !paused && speeds.len() > 1 {
                let list = speeds
                    .iter()
                    .map(|speed| format_speed(*speed as f64))
                    .collect::<Vec<_>>()
                    .join("   ");
                ui.label(RichText::new(list).size(12.0).color(palette.dim));
            }
            // Why it waits before a try, or that it is reconnecting: without
            // it a frozen bar looks like a hang.
            if let Some(detail) = snap.detail().filter(|_| !finished) {
                ui.add(
                    egui::Label::new(RichText::new(detail).size(12.0).color(palette.dim)).wrap(),
                );
            }
            if failed {
                if let Some(error) = snap.error() {
                    ui.add(
                        egui::Label::new(RichText::new(error).size(12.0).color(palette.fail))
                            .wrap(),
                    );
                }
            }
        });
    ui.add_space(4.0);
    action
}

impl GuiApp {
    pub(super) fn queue_ui(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        let jobs = self.session.jobs();
        // An empty queue is one centred line, as in torrenter: no header.
        if jobs.is_empty() {
            self.job_query.clear();
            ui.centered_and_justified(|ui| {
                glass_label(ui, "no jobs yet — paste a link above", 14.0, palette.dim);
            });
            return;
        }
        let any_finished = jobs.iter().any(|job| job.snapshot.is_finished());
        ui.horizontal(|ui| {
            glass_label(ui, format!("queue ({})", jobs.len()), 14.0, palette.dim);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if any_finished && ui.small_button("clear finished").clicked() {
                    self.session.clear_finished();
                }
            });
        });
        search_row(
            ui,
            palette,
            &mut self.job_query,
            "job-search",
            "type something…",
        );
        ui.add_space(6.0);
        let visible: Vec<&Job> = jobs
            .iter()
            .rev()
            .filter(|job| job_matches(job, &self.job_query))
            .collect();
        if visible.is_empty() {
            ui.centered_and_justified(|ui| {
                glass_label(ui, "no jobs match that search", 14.0, palette.dim);
            });
            return;
        }
        let mut actions = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, job) in visible.into_iter().enumerate() {
                    if let Some(action) = job_row(ui, job, palette, index % 2 == 1) {
                        actions.push(action);
                    }
                }
            });
        for action in actions {
            match action {
                RowAction::TogglePause(id) => {
                    if let Err(error) = self.session.toggle_pause(id) {
                        self.toast_fail(error);
                    }
                }
                RowAction::Stop(id) => self.session.stop(id),
                RowAction::Restart(id) => {
                    if let Err(error) = self.session.restart(id) {
                        self.toast_fail(error);
                    }
                }
                RowAction::Remove(id) => self.session.remove(id),
                RowAction::Open(path) => {
                    if let Err(error) = open::that(&path) {
                        self.toast_fail(format!("could not open {}: {error}", path.display()));
                    }
                }
            }
            self.session.persist(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_job(title: &str, url: &str, dir: &str) -> Job {
        let request = DownloadRequest {
            url: url.into(),
            title: title.into(),
            kind: DownloadKind::Audio,
            video_format: None,
            audio_format: Some("140".into()),
            name: "clip".into(),
            dir: PathBuf::from(dir),
            trim_start: None,
            trim_end: None,
            expected_size: 0,
            audio_language: Some("en".into()),
            embed: false,
        };
        Job {
            id: 1,
            request,
            snapshot: Arc::new(JobSnapshot::default()),
            added: "2026-11-26 10:00".into(),
            extra: Default::default(),
        }
    }

    /// The row as drawn off screen: every text it lays out, and how many
    /// cells of its piece map are lit.
    fn drawn(job: &Job) -> (Vec<String>, usize) {
        let palette = theme(ThemeId::Amber);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 320.0),
            )),
            ..Default::default()
        };
        let output = egui::Context::default().run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    job_row(ui, job, palette, false);
                });
        });
        let texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_string()),
                _ => None,
            })
            .collect();
        // The map's cells are 5 px high; the bar above them 8.
        let lit = output
            .shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) => rect.fill != palette.bg && rect.rect.height() < 6.0,
                _ => false,
            })
            .count();
        (texts, lit)
    }

    #[test]
    fn a_split_stream_says_what_its_connections_do() {
        let job = sample_job("Sintel", "https://example.com/v", "/tmp/ytd");
        let snap = &job.snapshot;
        let handle = ProgressHandle::Gui(std::sync::Arc::clone(snap));
        handle.set_status(progress::DOWNLOADING);
        handle.set_length(100 * 1024 * 1024);
        handle.set_position(40 * 1024 * 1024);
        handle.set_rate(Some(2_500_000.0), Some(26));
        snap.set_max_connections(4);
        snap.set_connections(4);
        snap.add_reconnect();
        snap.add_reconnect();
        snap.set_connection_speeds(vec![900_000, 800_000, 500_000, 300_000]);
        // Twelve pieces, all in.
        snap.set_pieces(Some(crate::aria2::PieceMap::new(
            vec![0xff, 0xf0],
            12,
            8 * 1024 * 1024,
        )));
        let (texts, lit) = drawn(&job);
        let joined = texts.join("\n");
        assert!(
            joined.contains("downloading  40.00 MB / 100.00 MB"),
            "{joined}"
        );
        assert!(joined.contains("2.38 MB/s"), "{joined}");
        assert!(joined.contains("eta ~26 seconds"), "{joined}");
        assert!(joined.contains("4 connections"), "{joined}");
        assert!(joined.contains("2 reconnects"), "{joined}");
        assert!(
            joined.contains("878.91 KB/s   781.25 KB/s   488.28 KB/s   292.97 KB/s"),
            "the speed of every connection: {joined}"
        );
        assert_eq!(lit, 12, "a cell per piece, all lit");

        // Paused (the engine sets the flag and the status): the map stays, the
        // connections' speeds go.
        snap.set_paused(true);
        handle.set_status(progress::PAUSED);
        let (texts, lit) = drawn(&job);
        let joined = texts.join("\n");
        assert!(joined.contains("paused"), "{joined}");
        assert!(!joined.contains("KB/s   "), "{joined}");
        assert!(!joined.contains("eta"), "{joined}");
        assert_eq!(lit, 12);

        // Done with: nothing of the connections is said any more.
        snap.set_paused(false);
        snap.mark_finished();
        let (texts, lit) = drawn(&job);
        let joined = texts.join("\n");
        assert!(joined.contains("done"), "{joined}");
        assert!(!joined.contains("connection"), "{joined}");
        assert_eq!(lit, 0);
    }

    /// Fewer connections at work than the setting allows: the row says so,
    /// and it says that no connection had to be opened again.
    #[test]
    fn a_row_says_how_many_of_the_allowed_connections_work() {
        let job = sample_job("Sintel", "https://example.com/v", "/tmp/ytd");
        let snap = &job.snapshot;
        let handle = ProgressHandle::Gui(std::sync::Arc::clone(snap));
        handle.set_status(progress::DOWNLOADING);
        snap.set_max_connections(4);
        snap.set_connections(1);
        let joined = drawn(&job).0.join("\n");
        assert!(joined.contains("1 of 4 connections"), "{joined}");
        assert!(joined.contains("no reconnects"), "{joined}");
        assert!(
            !joined.contains("KB/s   "),
            "one connection's speed is the job's: {joined}"
        );
        // The setting met.
        snap.set_connections(4);
        let joined = drawn(&job).0.join("\n");
        assert!(joined.contains("4 connections"), "{joined}");
        assert!(!joined.contains(" of 4 "), "{joined}");
    }

    #[test]
    fn a_row_names_the_language_of_its_sound() {
        let mut job = sample_job("Sintel", "https://example.com/v", "/tmp/ytd");
        let joined = drawn(&job).0.join("\n");
        assert!(joined.contains("MP3 · English"), "{joined}");
        assert!(job_matches(&job, "english"));
        assert!(job_matches(&job, "ENGLISH"));
        assert!(!job_matches(&job, "german"));
        // A job queued before the language was kept says nothing of it.
        job.request.audio_language = None;
        let joined = drawn(&job).0.join("\n");
        assert!(joined.contains("MP3"), "{joined}");
        assert!(!joined.contains("English"), "{joined}");
        assert!(!job_matches(&job, "english"));
        // A code without a name is shown as it is.
        job.request.audio_language = Some("qtx".into());
        let joined = drawn(&job).0.join("\n");
        assert!(joined.contains("MP3 · qtx"), "{joined}");
    }

    #[test]
    fn empty_search_matches_every_job() {
        let job = sample_job("Sintel", "https://example.com/v", "/tmp/ytd");
        assert!(job_matches(&job, ""));
        assert!(job_matches(&job, "   "));
    }

    #[test]
    fn search_matches_title_url_and_folder() {
        let job = sample_job(
            "Sintel Trailer",
            "https://example.com/watch?v=abc",
            "/tmp/clips",
        );
        assert!(job_matches(&job, "sintel"));
        assert!(job_matches(&job, "watch?v=ABC"));
        assert!(job_matches(&job, "clips"));
        assert!(job_matches(&job, "queued"), "status");
        assert!(job_matches(&job, "2026-11-26"), "date added");
        assert!(!job_matches(&job, "big buck bunny"));
    }
}
