use fuzzy_match::match_indices_case_insensitive;
use itertools::Itertools;
use warpui::{AppContext, Entity, ModelContext, ModelHandle, SingletonEntity};

use crate::projects::ProjectManagementModel;
use crate::search::command_palette::mixer::CommandPaletteItemAction;
use crate::search::data_source::{Query, QueryResult};
use crate::search::mixer::{DataSourceRunErrorWrapper, SyncDataSource};
