use warpui::elements::{
    Align, Flex, Hoverable, MouseStateHandle, ParentElement, SavePosition, Shrinkable,
};
use warpui::presenter::ChildView;
use warpui::{Element, Entity, FocusContext, TypedActionView, View, ViewContext, ViewHandle};

use super::index::{DriveIndex, DriveIndexAction};
use super::items::WarpDriveItemId;
use super::{CloudObjectTypeAndId, DriveObjectType};
use crate::ai::document::ai_document_model::AIDocumentId;
use crate::cloud_object::{Owner, Space};
use crate::env_vars::CloudEnvVarCollection;
use crate::env_vars::manager::EnvVarCollectionSource;
use crate::notebooks::manager::NotebookSource;
use crate::server::ids::{ServerId, SyncId};
use crate::workflows::manager::WorkflowOpenSource;
use crate::workflows::{CloudWorkflow, WorkflowViewMode};

pub const MIN_SIDEBAR_WIDTH: f32 = 250.;
pub const MAX_SIDEBAR_WIDTH_RATIO: f32 = 0.75;

pub const WARP_DRIVE_POSITION_ID: &str = "warp_drive";

/// The sidebar that houses Warp Drive.
/// `DrivePanel` is different from `DriveIndex` in that it is responsible for
/// how Warp Drive interacts with the workspace and the rest of the app, whereas
/// `DriveIndex` is the main warp drive view and responsible for the internals of Warp Drive.
pub struct DrivePanel {
    index_view: ViewHandle<DriveIndex>,
    mouse_state_handles: MouseStateHandles,
}

#[derive(Clone, Default)]
struct MouseStateHandles {
    focus_panel_mouse_state: MouseStateHandle,
}

#[derive(Clone, Debug)]
pub enum DrivePanelAction {
    /// Open the search dialog.
    OpenSearch,
    /// Focus WD panel (via single click)
    FocusDriveIndex,
}

#[derive(Clone, Debug)]
pub enum DrivePanelEvent {
    RunWorkflow(Box<CloudWorkflow>),
    InvokeEnvironmentVariables {
        env_var_collection: Box<CloudEnvVarCollection>,
        in_subshell: bool,
    },
    OpenSearch,
    OpenSharedObjectsCreationDeniedModal(DriveObjectType, ServerId),
    OpenTeamSettingsPage,
    OpenAIFactCollection,
    OpenMCPServerCollection,
    OpenImportModal {
        owner: Owner,
        initial_folder_id: Option<SyncId>,
    },
    OpenWorkflowModalWithNew {
        space: Space,
        initial_folder_id: Option<SyncId>,
    },
    OpenWorkflowModalWithCloudWorkflow(SyncId),
    OpenNotebook(NotebookSource),
    OpenEnvVarCollection(EnvVarCollectionSource),
    OpenWorkflowInPane(WorkflowOpenSource, WorkflowViewMode),
    FocusWarpDrive,
    AttachPlanAsContext(AIDocumentId),
}

impl DrivePanel {
    /// Sets the child view back to a default state
    fn save_and_clear_child_view(&mut self, ctx: &mut ViewContext<Self>) {
        self.reset_all_menus(ctx);
    }

    /// Reset all context menus in all views
    fn reset_all_menus(&mut self, ctx: &mut ViewContext<Self>) {
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.reset_and_open_to_main_index(ctx);
            index_view.reset_menus(ctx);
        });
    }

    pub fn move_object_to_team_owner(
        &mut self,
        cloud_object_type_and_id: CloudObjectTypeAndId,
        space: Space,
        ctx: &mut ViewContext<Self>,
    ) {
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.move_object_to_team_owner(&cloud_object_type_and_id, space, ctx);
        })
    }

    pub fn set_selected_object(
        &mut self,
        id: Option<WarpDriveItemId>,
        ctx: &mut ViewContext<Self>,
    ) {
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.set_selected_object(id, ctx);
        });
    }

    pub fn open_cloud_object_dialog(
        &mut self,
        cloud_object_type: DriveObjectType,
        space: Space,
        initial_folder_id: Option<SyncId>,
        ctx: &mut ViewContext<Self>,
    ) {
        self.save_and_clear_child_view(ctx);
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.handle_action(
                &DriveIndexAction::create_object(cloud_object_type, space, initial_folder_id),
                ctx,
            )
        });
        ctx.notify();
    }

    pub fn create_workflow_with_content(
        &mut self,
        space: Space,
        initial_folder_id: Option<SyncId>,
        content: String,
        is_for_agent_mode: bool,
        ctx: &mut ViewContext<Self>,
    ) {
        self.save_and_clear_child_view(ctx);
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.handle_action(
                &DriveIndexAction::CreateWorkflowWithContent {
                    space,
                    initial_folder_id,
                    content,
                    is_for_agent_mode,
                },
                ctx,
            )
        });
        ctx.notify();
    }

    /// This functions sets the index of a focused Warp Drive item.
    pub fn set_focused_index(&mut self, focused_index: Option<usize>, ctx: &mut ViewContext<Self>) {
        self.index_view.update(ctx, |index, ctx| {
            index.set_focused_index(focused_index, true, ctx);
        })
    }

    pub fn set_focused_item(&mut self, item_id: WarpDriveItemId, ctx: &mut ViewContext<Self>) {
        self.index_view.update(ctx, |index, ctx| {
            ctx.focus(&self.index_view);
            index.set_focused_item(item_id, true, ctx);
        })
    }

    pub fn reset_focused_index_in_warp_drive(
        &mut self,
        should_scroll: bool,
        ctx: &mut ViewContext<Self>,
    ) {
        self.index_view.update(ctx, |index, ctx| {
            index.reset_focused_index_in_warp_drive(should_scroll, ctx);
        })
    }

    pub fn reset_and_open_to_main_index(&mut self, ctx: &mut ViewContext<Self>) {
        self.index_view.update(ctx, |index, ctx| {
            index.reset_and_open_to_main_index(ctx);
        })
    }

    pub fn undo_trash(
        &mut self,
        cloud_object_type_and_id: &CloudObjectTypeAndId,
        ctx: &mut ViewContext<Self>,
    ) {
        self.index_view.update(ctx, |index_view, ctx| {
            index_view.untrash_object(cloud_object_type_and_id, ctx)
        });
    }
}

impl View for DrivePanel {
    fn ui_name() -> &'static str {
        "WarpDrivePanel"
    }

    fn on_focus(&mut self, focus_ctx: &FocusContext, ctx: &mut ViewContext<Self>) {
        if focus_ctx.is_self_focused() {
            ctx.focus(&self.index_view);
        }
    }

    fn render(&self, _app: &warpui::AppContext) -> Box<dyn warpui::Element> {
        let body = Hoverable::new(
            self.mouse_state_handles.focus_panel_mouse_state.clone(),
            |_| {
                Align::new(
                    SavePosition::new(
                        ChildView::new(&self.index_view).finish(),
                        WARP_DRIVE_POSITION_ID,
                    )
                    .finish(),
                )
                .top_center()
                .finish()
            },
        )
        .on_click(move |ctx, _, _| {
            ctx.dispatch_typed_action(DrivePanelAction::FocusDriveIndex);
        })
        .finish();

        let mut col = Flex::column();
        col.add_child(Shrinkable::new(1., body).finish());
        col.with_main_axis_size(warpui::elements::MainAxisSize::Max)
            .finish()
    }
}

impl Entity for DrivePanel {
    type Event = DrivePanelEvent;
}

impl TypedActionView for DrivePanel {
    type Action = DrivePanelAction;

    fn handle_action(&mut self, action: &DrivePanelAction, ctx: &mut ViewContext<Self>) {
        match action {
            DrivePanelAction::OpenSearch => ctx.emit(DrivePanelEvent::OpenSearch),
            DrivePanelAction::FocusDriveIndex => {
                ctx.focus(&self.index_view);
                // should_scroll is set to false here in order to not let menu clicks autoscroll WD index
                self.reset_focused_index_in_warp_drive(false, ctx);
            }
        }
    }
}

pub(crate) mod styles {
    /// Right padding between the search button and the close button.
    pub const SEARCH_BUTTON_PADDING_RIGHT: f32 = 4.;
}
