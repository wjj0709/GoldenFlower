// src/main.rs
mod models;
mod server;
mod client;
mod database;

use clap::{Parser, Subcommand};
use colored::Colorize;
use models::GameConfig;

#[derive(Parser)]
#[command(name = "golden-flower")]
#[command(about = "多人扎金花游戏 - 支持房间系统、排行榜、观战模式、断线重连")]
#[command(version = "2.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 启动服务器
    Server {
        /// 服务器地址 [default: 127.0.0.1:8080]
        #[arg(short, long, default_value = "127.0.0.1:8080")]
        addr: String,
        
        /// 最小玩家数 [default: 2]
        #[arg(short = 'n', long, default_value = "2")]
        min_players: usize,
        
        /// 最大玩家数 [default: 17]
        #[arg(short = 'm', long, default_value = "17")]
        max_players: usize,
        
        /// 小盲注 [default: 10]
        #[arg(short = 's', long, default_value = "10")]
        small_blind: u32,
        
        /// 大盲注 [default: 20]
        #[arg(short = 'b', long, default_value = "20")]
        big_blind: u32,
        
        /// 初始筹码 [default: 1000]
        #[arg(short = 'c', long, default_value = "1000")]
        initial_chips: u32,
        
        /// 允许观战 [default: true]
        #[arg(long, default_value = "true")]
        allow_spectators: bool,
        
        /// 启用断线重连 [default: true]
        #[arg(long, default_value = "true")]
        enable_reconnect: bool,
    },
    
    /// 启动客户端
    Client {
        /// 服务器地址 [default: 127.0.0.1:8080]
        #[arg(short, long, default_value = "127.0.0.1:8080")]
        addr: String,
        
        /// 玩家名称
        #[arg(short, long)]
        name: String,
        
        /// 自动加入房间ID (可选)
        #[arg(long)]
        room: Option<String>,
        
        /// 观战模式
        #[arg(long)]
        spectate: bool,
        
        /// 重连令牌
        #[arg(long)]
        reconnect: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    
    match cli.command {
        Commands::Server { 
            addr, 
            min_players, 
            max_players, 
            small_blind, 
            big_blind,
            initial_chips,
            allow_spectators,
            enable_reconnect,
        } => {
            if min_players < 2 {
                eprintln!("错误：最小玩家数不能少于2");
                return Ok(());
            }
            if max_players > 17 {
                eprintln!("错误：最大玩家数不能超过17");
                return Ok(());
            }
            if min_players > max_players {
                eprintln!("错误：最小玩家数不能大于最大玩家数");
                return Ok(());
            }
            
            println!("{}", "=".repeat(60));
            println!("{}", "🎮 扎金花游戏服务器 v2.0 🎮".green().bold());
            println!("{}", "=".repeat(60));
            println!("地址: {}", addr);
            println!("玩家数: {}-{}", min_players, max_players);
            println!("盲注: {}/{}", small_blind, big_blind);
            println!("初始筹码: {}", initial_chips);
            println!("观战模式: {}", if allow_spectators { "开启" } else { "关闭" });
            println!("断线重连: {}", if enable_reconnect { "开启" } else { "关闭" });
            println!("数据目录: data/");
            println!("{}", "=".repeat(60));
            println!("服务器正在运行...");
            
            let config = GameConfig {
                min_players,
                max_players,
                small_blind,
                big_blind,
                allow_spectators,
                enable_reconnect,
                initial_chips,
            };
            
            let server = server::GameServer::new(config);
            server.run(&addr).await?;
        }
        
        Commands::Client { 
            addr, 
            name,
            room,
            spectate,
            reconnect,
        } => {
            if name.is_empty() {
                eprintln!("错误：玩家名称不能为空");
                return Ok(());
            }
            
            println!("{}", "=".repeat(50));
            println!("{}", "🎮 扎金花游戏客户端 v2.0 🎮".green().bold());
            println!("{}", "=".repeat(50));
            println!("服务器: {}", addr);
            println!("玩家: {}", name);
            
            if let Some(room_id) = room {
                println!("房间: {}", room_id);
            }
            
            if spectate {
                println!("模式: {}", "观战".blue());
            }
            
            if let Some(token) = reconnect {
                println!("重连令牌: {}", token);
            }
            
            println!("{}", "=".repeat(50));
            
            let mut client = client::GameClient::new(name, addr);
            match client.connect().await {
                Ok(_) => println!("客户端正常退出"),
                Err(e) => eprintln!("客户端错误: {}", e),
            }
        }
    }
    
    Ok(())
}