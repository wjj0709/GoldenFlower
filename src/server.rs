use goldflower::network::server::GameServer;
use std::env;
use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();

    let args: Vec<String> = env::args().collect();
    let address = if args.len() > 1 {
        args[1].clone()
    } else {
        "127.0.0.1:8080".to_string()
    };

    println!("启动炸金花游戏服务器...");
    println!("监听地址: {}", address);
    println!("最小玩家: 2人");
    println!("最大玩家: 17人");

    let mut server = GameServer::new();
    server.start(&address).await?;

    Ok(())
}