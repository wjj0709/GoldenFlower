//! 请求处理模块
//! 包含所有HTTP请求处理程序

pub mod game_handler;

// 重新导出
pub use game_handler::*;