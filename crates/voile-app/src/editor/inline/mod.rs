mod display;
mod edit;
mod geometry;
mod keys;
mod markup;
mod spans;
mod state;
mod widget;

#[cfg(feature = "inline-spike")]
mod spike;

#[cfg(test)]
mod tests;

#[cfg(feature = "inline-spike")]
pub(crate) use spike::run;
