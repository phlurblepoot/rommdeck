//! Home's commands on [`Core`]: load a size class's layout (building the
//! first-run layout when there is none), edit it, undo, zoom, scroll mode,
//! reset, and the add picker. Every change is saved at once.

use std::collections::HashMap;
use std::sync::Mutex;

use rd_library::query::{self, GameQuery, Sort};

use super::editor::HomeEditor;
use super::first_run::{self, FirstRunInput, PlatformFacts};
use super::grid;
use super::grid::EditOp;
use super::model::{ScrollMode, SizeClass, SmartFolder, TileContent, TileSize, WidgetKind};
use super::resolve::{self, AddOption, HomeAddView, HomeLayoutView, HomeTileView, TileView};
use super::store::{self, Stored};
use crate::account::Account;
use crate::error::{CoreError, Result};
use crate::{Core, Shared, browse};

/// Games the add picker lists.
pub const ADD_PICKER_GAMES: u32 = 40;

/// The editors of the paired server's size classes that have been loaded,
/// with their undo steps.
#[derive(Debug, Default)]
pub struct HomeMemory {
    editors: Mutex<HashMap<SizeClass, HomeEditor>>,
}

fn lib<T>(r: anyhow::Result<T>) -> Result<T> {
    r.map_err(CoreError::from_anyhow)
}

/// The first full library sync has finished, so a tile whose game is not
/// in the mirror is really gone.
fn library_ready(a: &Account) -> bool {
    a.record().last_full_sync_at.is_some()
}

/// The first-run tiles for today's library.
fn first_run_items(s: &Shared, a: &Account) -> Result<Vec<(TileContent, TileSize)>> {
    let input = s.with_db(|c| {
        let recent = lib(query::recently_played(
            c,
            a.server_id,
            first_run::GAMES as u32 + 1,
        ))?;
        let platforms = lib(query::platforms(c, a.server_id))?;
        Ok(FirstRunInput {
            recently_played: recent.into_iter().map(|g| g.id).collect(),
            platforms: platforms
                .into_iter()
                .map(|p| PlatformFacts {
                    id: p.id,
                    name: p.name,
                    game_count: p.game_count,
                })
                .collect(),
        })
    })?;
    Ok(first_run::contents(&input))
}

fn save(s: &Shared, a: &Account, editor: &HomeEditor) -> Result<()> {
    s.with_db(|c| store::save(c, a.server_id, editor.class(), editor.layout()))
}

/// The stored layout, or a first-run one. The flag says whether it is
/// stored: a first-run layout is only saved once the library has synced
/// (so it has games in it) or the user edits it.
fn load(s: &Shared, a: &Account, class: SizeClass) -> Result<(HomeEditor, bool)> {
    let stored = s.with_db(|c| store::load(c, a.server_id, class))?;
    let first_run = |s: &Shared| -> Result<HomeEditor> {
        Ok(HomeEditor::first_run(class, &first_run_items(s, a)?))
    };
    Ok(match stored {
        Some(Stored::Layout(layout)) => {
            let (editor, repaired) = HomeEditor::new(class, layout);
            if repaired {
                save(s, a, &editor)?;
            }
            (editor, true)
        }
        Some(Stored::TooNew(version)) => {
            // Shown as a first run and left alone until the user edits.
            tracing::warn!(
                class = class.as_str(),
                version,
                "the Home layout is from a newer RommDeck; showing the first-run layout"
            );
            (first_run(s)?, false)
        }
        Some(Stored::Unreadable) | None => {
            let editor = first_run(s)?;
            let ready = library_ready(a);
            if ready {
                save(s, a, &editor)?;
            }
            (editor, ready)
        }
    })
}

/// Run `f` on the class's editor (loading it first) and save when it says
/// it changed something. Returns the editor as it is afterwards.
fn with_editor(
    s: &Shared,
    a: &Account,
    class: SizeClass,
    f: impl FnOnce(&mut HomeEditor) -> Result<bool>,
) -> Result<HomeEditor> {
    let mut editors = a
        .home
        .editors
        .lock()
        .map_err(|_| CoreError::Internal("Home lock poisoned".into()))?;
    let mut stored = editors.contains_key(&class);
    if !stored {
        let (editor, saved) = load(s, a, class)?;
        stored = saved;
        editors.insert(class, editor);
    }
    let editor = editors.get_mut(&class).expect("inserted above");
    let result = f(editor).and_then(|changed| {
        if changed {
            save(s, a, editor)?;
        }
        Ok(changed)
    });
    let snapshot = editor.clone();
    let keep = stored || result.as_ref().is_ok_and(|changed| *changed);
    if !keep {
        // Not stored yet: built again next time (the library may have synced).
        editors.remove(&class);
    }
    result.map(|_| snapshot)
}

fn view(s: &Shared, editor: &HomeEditor, views: &HashMap<String, TileView>) -> HomeLayoutView {
    let layout = editor.layout();
    let grid = editor.grid();
    let rows = grid.rows;
    let page_columns = editor.class().page_columns(rows);
    let columns = match grid.page_cols {
        Some(p) => grid::pages(&layout.tiles, grid) * p,
        None => grid::extent(&layout.tiles),
    };
    HomeLayoutView {
        class: editor.class(),
        zoom: layout.zoom,
        rows,
        scroll: layout.scroll,
        page_columns,
        columns,
        edited: layout.edited,
        can_undo: editor.can_undo(),
        tiles: layout
            .tiles
            .iter()
            .filter_map(|t| {
                Some(HomeTileView {
                    tile: t.clone(),
                    next_size: t.content.next_size(t.size),
                    view: views.get(&t.key())?.clone(),
                })
            })
            .collect(),
        sync_progress: s.library_progress(),
    }
}

/// What the editor's tiles show, then the view. On a load, tiles whose
/// game, platform or collection is gone leave the layout (once the library
/// has synced; before that they are only hidden).
fn resolve_and_view(
    s: &Shared,
    a: &Account,
    mut editor: HomeEditor,
    prune: bool,
) -> Result<HomeLayoutView> {
    let contents: Vec<&TileContent> = editor.layout().tiles.iter().map(|t| &t.content).collect();
    let cp = TileContent::Widget {
        widget: WidgetKind::ContinuePlaying,
    };
    let views = resolve::resolve(s, a, &contents, editor.layout().contains(&cp))?;
    let missing = resolve::missing_keys(&contents, &views);
    if prune && !missing.is_empty() && library_ready(a) {
        tracing::info!(
            count = missing.len(),
            "dropping Home tiles whose games, platforms or collections are gone"
        );
        editor = with_editor(s, a, editor.class(), |e| {
            Ok(e.retain(|c| !missing.contains(&c.key())))
        })?;
    }
    Ok(view(s, &editor, &views))
}

fn edit_and_view(
    s: &Shared,
    class: SizeClass,
    f: impl FnOnce(&Shared, &Account, &mut HomeEditor) -> Result<bool>,
) -> Result<HomeLayoutView> {
    let a = s.require_account()?;
    let editor = with_editor(s, &a, class, |e| f(s, &a, e))?;
    resolve_and_view(s, &a, editor, false)
}

impl Core {
    /// A size class's Home (design 05 §5.2), built from the first-run
    /// layout the first time.
    pub fn home_layout(&self, class: SizeClass) -> Result<HomeLayoutView> {
        let s = &self.shared;
        let a = s.require_account()?;
        let editor = with_editor(s, &a, class, |_| Ok(false))?;
        resolve_and_view(s, &a, editor, true)
    }

    /// Move, nudge, resize, add or remove a tile. `continues` joins the
    /// edit to the previous undo step (the later steps of one drag).
    pub fn home_edit(
        &self,
        class: SizeClass,
        op: EditOp,
        continues: bool,
    ) -> Result<HomeLayoutView> {
        edit_and_view(&self.shared, class, |_, _, e| {
            e.apply(&op, continues)
                .map_err(|err| CoreError::Invalid(err.to_string()))
        })
    }

    /// Take the last change back (nothing happens when there is none).
    pub fn home_undo(&self, class: SizeClass) -> Result<HomeLayoutView> {
        edit_and_view(&self.shared, class, |_, _, e| Ok(e.undo()))
    }

    /// Zoom level 1–5 (clamped); the tiles reflow.
    pub fn home_set_zoom(&self, class: SizeClass, zoom: u8) -> Result<HomeLayoutView> {
        edit_and_view(&self.shared, class, |_, _, e| Ok(e.set_zoom(zoom)))
    }

    pub fn home_set_scroll_mode(
        &self,
        class: SizeClass,
        mode: ScrollMode,
    ) -> Result<HomeLayoutView> {
        edit_and_view(&self.shared, class, |_, _, e| Ok(e.set_scroll(mode)))
    }

    /// Back to the first-run layout for today's library (undoable).
    pub fn home_reset(&self, class: SizeClass) -> Result<HomeLayoutView> {
        edit_and_view(&self.shared, class, |s, a, e| {
            e.reset(&first_run_items(s, a)?);
            Ok(true)
        })
    }

    /// What the add picker offers: widgets, smart folders, platforms,
    /// collections, and games matching `search` (else the games played most
    /// recently).
    pub fn home_add_options(&self, class: SizeClass, search: Option<&str>) -> Result<HomeAddView> {
        let s = &self.shared;
        let a = s.require_account()?;
        let editor = with_editor(s, &a, class, |_| Ok(false))?;
        let layout = editor.layout();
        let search = search.map(str::trim).filter(|t| !t.is_empty());
        let games_query = GameQuery {
            search: search.map(str::to_owned),
            sort: if search.is_some() {
                Sort::Name
            } else {
                Sort::LastPlayed
            },
            ..GameQuery::default()
        };
        let (games, collections) = s.with_db(|c| {
            Ok((
                lib(query::games(
                    c,
                    a.server_id,
                    &games_query,
                    0,
                    ADD_PICKER_GAMES,
                ))?
                .1,
                lib(query::collections(c, a.server_id))?,
            ))
        })?;
        let platforms = browse::platforms(s)?;
        let sections: [Vec<TileContent>; 5] = [
            WidgetKind::ALL
                .iter()
                .map(|w| TileContent::Widget { widget: *w })
                .collect(),
            SmartFolder::ALL
                .iter()
                .map(|f| TileContent::SmartFolder { folder: *f })
                .collect(),
            platforms
                .iter()
                .map(|p| TileContent::Platform {
                    platform_id: p.platform.id,
                })
                .collect(),
            collections
                .iter()
                .map(|c| TileContent::Collection {
                    collection_id: c.id,
                    smart: c.is_smart,
                })
                .collect(),
            games
                .iter()
                .map(|g| TileContent::Game { game_id: g.id })
                .collect(),
        ];
        let all: Vec<&TileContent> = sections.iter().flatten().collect();
        let cp = TileContent::Widget {
            widget: WidgetKind::ContinuePlaying,
        };
        let views = resolve::resolve(s, &a, &all, layout.contains(&cp))?;
        let [widgets, smart_folders, platforms, collections, games] = sections.map(|section| {
            section
                .into_iter()
                .filter_map(|content| {
                    Some(AddOption {
                        on_home: layout.contains(&content),
                        view: views.get(&content.key())?.clone(),
                        content,
                    })
                })
                .collect::<Vec<_>>()
        });
        Ok(HomeAddView {
            widgets,
            smart_folders,
            platforms,
            collections,
            games,
        })
    }
}
