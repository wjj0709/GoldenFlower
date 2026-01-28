use goldflower::network::client::GameClient;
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

    let name = if args.len() > 2 {
        args[2].clone()
    } else {
        "Player".to_string()
    };

    println!("连接到炸金花游戏服务器...");
    println!("服务器地址: {}", address);
    println!("玩家名称: {}", name);

    let mut client = GameClient::connect(&address, name).await?;
    client.run().await?;

    Ok(())
}