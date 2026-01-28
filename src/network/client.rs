use crate::protocol::messages::*;
use tokio::net::TcpStream;
use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};
use tokio::sync::mpsc;
use colored::*;
use anyhow::Result;

pub struct GameClient {
    stream: TcpStream,
    player_id: Option<u32>,
    name: String,
}

impl GameClient {
    pub async fn connect(address: &str, name: String) -> Result<Self> {
        let stream = TcpStream::connect(address).await?;
        println!("已连接到服务器 {}", address);

        Ok(GameClient {
            stream,
            player_id: None,
            name,
        })
    }

    pub async fn run(&mut self) -> Result<()> {
        let (read_half, write_half) = self.stream.split();
        let mut reader = BufReader::new(read_half);
        let mut writer = write_half;
        let mut line = String::new();

        // 发送加入消息
        let join_msg = ClientMessage::Join {
            name: self.name.clone(),
        };
        let json = serde_json::to_string(&join_msg)?;
        writer.write_all(format!("{}\n", json).as_bytes()).await?;

        // 启动用户输入处理
        let (tx, mut rx) = mpsc::channel(100);
        tokio::spawn(async move {
            let mut stdin = BufReader::new(tokio::io::stdin());
            let mut buffer = String::new();

            loop {
                buffer.clear();
                if stdin.read_line(&mut buffer).await.is_ok() {
                    let input = buffer.trim().to_string();
                    if !input.is_empty() {
                        let _ = tx.send(input).await;
                    }
                }
            }
        });

        // 主循环
        loop {
            tokio::select! {
                // 接收服务器消息
                result = reader.read_line(&mut line) => {
                    if result? == 0 {
                        println!("服务器断开连接");
                        break;
                    }

                    let msg: ServerMessage = match serde_json::from_str(&line) {
                        Ok(msg) => msg,
                        Err(e) => {
                            println!("解析消息失败: {}", e);
                            continue;
                        }
                    };

                    self.handle_server_message(msg).await;
                    line.clear();
                }

                // 处理用户输入
                Some(input) = rx.recv() => {
                    self.handle_user_input(&input, &mut writer).await?;
                }
            }
        }

        Ok(())
    }

    async fn handle_server_message(&mut self, msg: ServerMessage) {
        match msg {
            ServerMessage::Welcome { player_id, players } => {
                self.player_id = Some(player_id);
                println!("{}", "欢迎加入炸金花游戏！".green().bold());
                println!("你的ID: {}", player_id);
                println!("当前玩家:");
                for player in players {
                    println!("  {} (筹码: {})", player.name, player.chips);
                }
            }
            ServerMessage::PlayerJoined(player) => {
                println!("玩家 {} 加入了游戏", player.name);
            }
            ServerMessage::PlayerLeft(player_id) => {
                println!("玩家 {} 离开了游戏", player_id);
            }
            ServerMessage::GameStateChanged(state) => {
                println!("游戏状态: {:?}", state);
            }
            ServerMessage::DealCards { cards, pot } => {
                println!("你的手牌: {:?}", cards);
                println!("当前底池: {}", pot);
            }
            ServerMessage::PlayerAction { player_id, action, pot } => {
                println!("玩家 {}: {:?} (底池: {})", player_id, action, pot);
            }
            ServerMessage::Turn { player_id, min_bet, time_limit } => {
                if Some(player_id) == self.player_id {
                    println!("{}", "轮到你了！".yellow().bold());
                    println!("最小下注: {}, 时间限制: {}秒", min_bet, time_limit);
                    print!("选择动作 (bet/call/check/fold/raise/allin): ");
                } else {
                    println!("玩家 {} 的回合", player_id);
                }
            }
            ServerMessage::Showdown { results } => {
                println!("{}", "摊牌结果:".green().bold());
                for result in results {
                    println!("玩家 {}: {:?} - {}", result.player_id, result.cards, result.hand_type);
                }
            }
            ServerMessage::Winner { player_id, amount } => {
                println!("玩家 {} 赢得 {} 筹码！", player_id, amount);
            }
            ServerMessage::Error(err) => {
                println!("{}: {}", "错误".red().bold(), err);
            }
            ServerMessage::Chat { player_id, message } => {
                println!("玩家 {}: {}", player_id, message);
            }
        }
    }

    async fn handle_user_input(&self, input: &str, writer: &mut tokio::io::WriteHalf<'_>) -> Result<()> {
        let parts: Vec<&str> = input.split_whitespace().collect();

        if parts.is_empty() {
            return Ok(());
        }

        let command = parts[0].to_lowercase();
        let msg = match command.as_str() {
            "ready" => ClientMessage::Ready,
            "leave" => ClientMessage::Leave,
            "chat" => {
                if parts.len() > 1 {
                    let message = parts[1..].join(" ");
                    ClientMessage::Chat(message)
                } else {
                    println!("请输入聊天内容");
                    return Ok(());
                }
            }
            "bet" => {
                if parts.len() > 1 {
                    if let Ok(amount) = parts[1].parse::<u32>() {
                        ClientMessage::Action(PlayerAction::Bet(amount))
                    } else {
                        println!("请输入有效的下注金额");
                        return Ok(());
                    }
                } else {
                    println!("请输入下注金额");
                    return Ok(());
                }
            }
            "call" => ClientMessage::Action(PlayerAction::Call),
            "check" => ClientMessage::Action(PlayerAction::Check),
            "fold" => ClientMessage::Action(PlayerAction::Fold),
            "raise" => {
                if parts.len() > 1 {
                    if let Ok(amount) = parts[1].parse::<u32>() {
                        ClientMessage::Action(PlayerAction::Raise(amount))
                    } else {
                        println!("请输入有效的加注金额");
                        return Ok(());
                    }
                } else {
                    println!("请输入加注金额");
                    return Ok(());
                }
            }
            "allin" => ClientMessage::Action(PlayerAction::AllIn),
            "help" => {
                self.show_help();
                return Ok(());
            }
            _ => {
                println!("未知命令，输入 'help' 查看帮助");
                return Ok(());
            }
        };

        let json = serde_json::to_string(&msg)?;
        writer.write_all(format!("{}\n", json).as_bytes()).await?;

        Ok(())
    }

    fn show_help(&self) {
        println!("{}", "可用命令:".green().bold());
        println!("  ready      - 准备开始游戏");
        println!("  bet <金额>  - 下注");
        println!("  call       - 跟注");
        println!("  check      - 过牌");
        println!("  fold       - 弃牌");
        println!("  raise <金额> - 加注");
        println!("  allin      - 全下");
        println!("  chat <消息> - 发送聊天消息");
        println!("  leave      - 离开游戏");
        println!("  help       - 显示帮助");
    }
}