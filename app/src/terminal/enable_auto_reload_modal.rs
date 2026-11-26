#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    SelectDenomination(usize),
    Cancel,
    Enable,
}
