pub mod calculation;
pub mod db;
pub mod domain;
pub mod error;
pub mod exports;
pub mod queries;
pub mod services;

pub fn app_info() -> &'static str {
    "Denbagus Collection Core"
}
