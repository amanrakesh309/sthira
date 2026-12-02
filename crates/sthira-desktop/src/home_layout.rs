use crate::AppState;
use sthira_core::home_layout::{HomeBlock, HomeLayout, HomeLayoutView, SavedItemTarget};

#[tauri::command]
pub fn cmd_get_home_layout(state: tauri::State<'_, AppState>) -> Result<HomeLayoutView, String> {
    state.engine.get_home_layout().map_err(|e| e.to_string())
}

fn target_is_object_instance(
    engine: &sthira_core::Engine,
    block: &HomeBlock,
) -> Result<bool, String> {
    if let HomeBlock::Item {
        target: SavedItemTarget::Artifact { id },
        ..
    } = block
    {
        let reader = engine.db().reader().map_err(|e| e.to_string())?;
        return sthira_core::db::objects_repo::get_object_instance(&reader, id)
            .map(|inst| inst.is_some())
            .map_err(|e| e.to_string());
    }
    Ok(false)
}

#[tauri::command]
pub fn cmd_save_home_layout(
    state: tauri::State<'_, AppState>,
    vault_id: String,
    revision: i64,
    layout: HomeLayout,
) -> Result<HomeLayoutView, String> {
    if crate::release_profile::PUBLIC_BETA {
        let previous = state.engine.get_home_layout().map_err(|e| e.to_string())?;
        for block in layout.blocks() {
            let is_deferred_block = matches!(block, HomeBlock::ObjectList { .. })
                || target_is_object_instance(&state.engine, block)?;
            if !is_deferred_block {
                continue;
            }
            let preserved = previous
                .state
                .layout
                .blocks()
                .any(|old| match (old, block) {
                    (
                        HomeBlock::ObjectList {
                            id: oid,
                            type_id: otype,
                            ..
                        },
                        HomeBlock::ObjectList {
                            id: nid,
                            type_id: ntype,
                            ..
                        },
                    ) => oid == nid && otype == ntype,
                    (
                        HomeBlock::Item {
                            id: oid,
                            target: otarget,
                            ..
                        },
                        HomeBlock::Item {
                            id: nid,
                            target: ntarget,
                            ..
                        },
                    ) => oid == nid && otarget == ntarget,
                    _ => false,
                });
            if !preserved {
                return Err(crate::release_profile::DEFERRED.into());
            }
        }
    }
    state
        .engine
        .save_home_layout(&vault_id, revision, layout)
        .map_err(|e| e.to_string())
}
