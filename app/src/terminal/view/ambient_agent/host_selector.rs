const MENU_WIDTH: f32 = 208.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Host {
    Warp,
    SelfHosted { slug: String },
}

impl Host {
    fn display_name(&self) -> &str {
        match self {
            Host::Warp => "Warp",
            Host::SelfHosted { slug } => slug.as_str(),
        }
    }
}
