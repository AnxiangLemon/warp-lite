#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum CloudAgentCapacityModalVariant {
    #[default]
    ConcurrentLimit,
    OutOfCredits,
}
