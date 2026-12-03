use super::Context;
use crate::hooks::guard::stage_file::{self, StageFile};
use std::path::Path;

pub(super) fn stage(ctx: &Context) -> Option<(String, String)> {
    let id = ctx.var("LOOM_STAGE_ID")?;
    let work_dir = ctx.var("LOOM_WORK_DIR")?;
    let StageFile::Found(file) = stage_file::find(Path::new(&work_dir), &id) else {
        return None;
    };
    let stage_type = stage_file::frontmatter_field(&file, "stage_type")?;
    Some((id, stage_type))
}
