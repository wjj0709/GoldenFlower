use crate::game::player;
use crate::protocol::messages::*;
use anyhow::{Context, Result};
use colored::*;
use std::io::{self, Write};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::windows::named_pipe::PipeEnd;
use tokio::sync::mpsc;

pub struct GameClient {
    stream: TcpStream,
    player_id: Option<u32>,
    name: String,
    game_state: GameState,
    current_turn: Option<u32>,
}

impl GameClient {
    pub async fn connect(address: &str, name: String) -> Result<Self> {
        let stream = TcpStream::connect(address)
            .await
            .with_context(|| format!("无法连接到服务器 {}", address))?;

        println!("{}", "✓ 已连接到服务器".green().bold());
        println!("服务器地址: {}", address);
        println!("玩家名称: {}", name);

        Ok(GameClient {
            stream,
            player_id: None,
            name,
            game_state: GameState::Waiting,
            current_turn: None,
        })
    }

    pub async fn run(self) -> Result<()> {
        let (read_half, write_half) = self.stream.into_split();
        let writer = Arc::new(tokio::sync::Mutex::new(write_half));
        let mut line = String::new();

        let mut reader = BufReader::new(read_half);

        let mut player_id = self.player_id;
        let mut game_state = self.game_state;
        let mut current_turn = self.current_turn;

        // 发送加入消息
        Self::send_join_message(&self.name, &writer).await?;

        // 启动用户输入处理任务
        let writer_clone = writer.clone();
        let input_task = tokio::spawn(async move {
            Self::handle_user_input(writer_clone).await;
        });

        // 显示命令帮助
        Self::show_help_static();

        // 主循环：接收服务器消息
        loop {
            line.clear();

            match reader.read_line(&mut line).await {
                Ok(0) => {
                    println!("{}", "服务器断开连接".red().bold());
                    break;
                }
                Ok(_) => {
                    let trimmed_line = line.trim();
                    if trimmed_line.is_empty() {
                        continue;
                    }

                    if let Err(e) = Self::process_server_message(
                        trimmed_line,
                        &writer,
                        &mut player_id,
                        &mut game_state,
                        &mut current_turn,
                    )
                    .await
                    {
                        println!("{}: {}", "处理消息错误".red(), e);
                    }
                }
                Err(e) => {
                    println!("{}: {}", "读取消息错误".red(), e);
                    break;
                }
            }
        }

        // 取消输入任务
        input_task.abort();

        Ok(())
    }

    async fn send_join_message(
        name: &str,
        writer: &Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    ) -> Result<()> {
        let join_msg = ClientMessage::Join {
            name: name.to_string(),
        };

        Self::send_message(&join_msg, writer).await?;
        println!("正在加入游戏...");

        Ok(())
    }

    async fn send_message(
        msg: &ClientMessage,
        writer: &Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    ) -> Result<()> {
        let json = serde_json::to_string(msg).context("序列化消息失败")?;

        let mut writer_lock = writer.lock().await;
        writer_lock
            .write_all(json.as_bytes())
            .await
            .context("发送消息失败")?;
        writer_lock
            .write_all(b"\n")
            .await
            .context("发送换行符失败")?;
        writer_lock.flush().await.context("刷新缓冲区失败")?;

        Ok(())
    }

    async fn process_server_message(
        json_line: &str,
        writer: &Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
        player_id: &mut Option<u32>,
        game_state: &mut GameState,
        current_turn: &mut Option<u32>,
    ) -> Result<()> {
        let msg: ServerMessage = serde_json::from_str(json_line)
            .with_context(|| format!("解析消息失败: {}", json_line))?;

        match &msg {
            ServerMessage::Welcome {
                player_id: pid,
                players,
            } => {
                *player_id = Some(*pid);
                println!("\n{}", "🎮 欢迎加入炸金花游戏！".green().bold());
                println!("你的玩家ID: {}", pid);
                println!("{}", "=".repeat(40));
                println!("当前在线玩家 ({}人):", players.len());
                for player in players {
                    let status = if player.is_ready {
                        "✓ 准备"
                    } else {
                        "○ 等待"
                    };
                    println!("  {} [{}] - 筹码: {}", player.name, status, player.chips);
                }
                println!("{}", "=".repeat(40));
                println!("输入 'ready' 准备开始游戏");
                println!("输入 'help' 查看所有命令");
            }

            ServerMessage::PlayerJoined(player) => {
                if player.id != player_id.unwrap_or(0) {
                    let status = if player.is_ready {
                        "已准备"
                    } else {
                        "已加入"
                    };
                    println!("👤 玩家 {} {} ({})", player.name, status, player.id);
                }
            }

            ServerMessage::PlayerLeft(player_id) => {
                println!("👋 玩家 {} 离开了游戏", player_id);
            }

            ServerMessage::GameStateChanged(state) => {
                *game_state = state.clone();
                let state_text = match state {
                    GameState::Waiting => "等待玩家",
                    GameState::Ready => "准备开始",
                    GameState::Dealing => "发牌中",
                    GameState::PreFlop => "第一轮下注",
                    GameState::Flop => "第二轮下注",
                    GameState::Turn => "第三轮下注",
                    GameState::River => "第四轮下注",
                    GameState::Showdown => "摊牌",
                    GameState::Finished => "游戏结束",
                };
                println!("\n📊 游戏状态: {}", state_text);
            }

            ServerMessage::DealCards { cards, pot } => {
                println!("\n{}", "🃏 发牌完成".green().bold());
                println!("你的手牌: {}", cards.join(" "));
                println!("当前底池: {}", pot);
                print!("> ");
                io::stdout().flush().ok();
            }

            ServerMessage::PlayerAction {
                player_id: pid,
                action,
                pot,
            } => {
                let action_text = match action {
                    PlayerAction::Bet(amount) => format!("下注 {}", amount),
                    PlayerAction::Raise(amount) => format!("加注到 {}", amount),
                    PlayerAction::Call => "跟注".to_string(),
                    PlayerAction::Check => "过牌".to_string(),
                    PlayerAction::Fold => "弃牌".to_string(),
                    PlayerAction::AllIn => "全下".to_string(),
                };

                if Some(*pid) == *player_id {
                    println!("👤 你: {}", action_text);
                } else {
                    println!("👤 玩家 {}: {}", pid, action_text);
                }

                if *pot > 0 {
                    println!("💰 当前底池: {}", pot);
                }

                print!("> ");
                io::stdout().flush().ok();
            }

            ServerMessage::Turn {
                player_id: pid,
                min_bet,
                time_limit: _,
            } => {
                *current_turn = Some(*pid);

                if Some(*pid) == *player_id {
                    println!("\n{}", "🎯 轮到你了！".yellow().bold());
                    if *min_bet > 0 {
                        println!("最小下注: {}，当前注额: {}", min_bet, min_bet);
                        println!("可用命令: call, raise <金额>, fold, allin");
                    } else {
                        println!("没有下注，你可以过牌或下注");
                        println!("可用命令: check, bet <金额>, fold, allin");
                    }
                    print!("> ");
                } else {
                    println!("\n⌛ 等待玩家 {} 行动...", pid);
                    print!("> ");
                }

                io::stdout().flush().ok();
            }

            ServerMessage::Showdown { results } => {
                println!("\n{}", "🏆 摊牌结果".green().bold());
                println!("{}", "=".repeat(40));
                for result in results {
                    let is_me = Some(result.player_id) == *player_id;
                    let prefix = if is_me { "👤 你" } else { "👤" };
                    println!(
                        "{} 玩家 {}: {} - {}",
                        prefix,
                        result.player_id,
                        result.cards.join(" "),
                        result.hand_type
                    );
                }
                println!("{}", "=".repeat(40));
                print!("> ");
                io::stdout().flush().ok();
            }

            ServerMessage::Winner {
                player_id: pid,
                amount,
            } => {
                if Some(*pid) == *player_id {
                    println!("\n{} 🎉 恭喜你赢得 {} 筹码！", "🏆".repeat(3), amount);
                } else {
                    println!("\n🎉 玩家 {} 赢得 {} 筹码！", pid, amount);
                }
                print!("> ");
                io::stdout().flush().ok();
            }

            ServerMessage::Error(err) => {
                println!("{} {}", "❌ 错误:".red().bold(), err);
                print!("> ");
                io::stdout().flush().ok();
            }

            ServerMessage::Chat {
                player_id: pid,
                message,
            } => {
                if Some(*pid) == *player_id {
                    println!("💬 你: {}", message);
                } else {
                    println!("💬 玩家 {}: {}", pid, message);
                }
                print!("> ");
                io::stdout().flush().ok();
            }
        }

        Ok(())
    }

    async fn handle_user_input(writer: Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>) {
        use tokio::io::{self, AsyncBufReadExt, BufReader};

        // 使用阻塞方式读取标准输入，避免Tokio的异步stdin问题
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin);
        let mut line = String::new();

        loop {
            line.clear();

            // 异步读取输入
            match reader.read_line(&mut line).await {
                Ok(0) => break, // EOF
                Ok(_) => {
                    let input = line.trim().to_string();
                    if input.is_empty() {
                        continue;
                    }

                    // 将输入发送到服务器
                    if let Err(e) = Self::process_user_input(&input, &writer).await {
                        println!("发送消息失败: {}", e);
                    }
                }
                Err(e) => {
                    println!("读取输入失败: {}", e);
                    break;
                }
            }
        }
    }

    async fn process_user_input(
        input: &str,
        writer: &Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    ) -> Result<()> {
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(());
        }

        let command = parts[0].to_lowercase();
        let msg = match command.as_str() {
            "ready" => {
                println!("✅ 已准备，等待其他玩家...");
                ClientMessage::Ready
            }

            "leave" | "exit" | "quit" => {
                println!("离开游戏...");
                ClientMessage::Leave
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
                    println!("用法: bet <金额>");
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
                    println!("用法: raise <金额>");
                    return Ok(());
                }
            }

            "allin" | "all" => ClientMessage::Action(PlayerAction::AllIn),

            "chat" => {
                if parts.len() > 1 {
                    let message = parts[1..].join(" ");
                    ClientMessage::Chat(message)
                } else {
                    println!("用法: chat <消息>");
                    return Ok(());
                }
            }

            "help" => {
                Self::show_help_static();
                return Ok(());
            }

            _ => {
                // 如果没有匹配命令，尝试作为聊天消息发送
                if !input.starts_with('/') {
                    ClientMessage::Chat(input.to_string())
                } else {
                    println!("未知命令: {}", input);
                    println!("输入 'help' 查看可用命令");
                    return Ok(());
                }
            }
        };

        // 发送消息到服务器
        let json = serde_json::to_string(&msg).context("序列化消息失败")?;

        let mut writer_lock = writer.lock().await;
        writer_lock
            .write_all(json.as_bytes())
            .await
            .context("发送消息失败")?;
        writer_lock
            .write_all(b"\n")
            .await
            .context("发送换行符失败")?;
        writer_lock.flush().await.context("刷新缓冲区失败")?;

        Ok(())
    }

    fn show_help_static() {
        println!("\n{}", "📖 可用命令:".cyan().bold());
        println!("{}", "=".repeat(40));

        println!("{}", "\n🎮 游戏命令:");
        println!("  ready           - 准备开始游戏");
        println!("  bet <金额>      - 下注");
        println!("  call            - 跟注");
        println!("  check           - 过牌");
        println!("  fold            - 弃牌");
        println!("  raise <金额>    - 加注");
        println!("  allin           - 全下");

        println!("{}", "\n💬 聊天命令:");
        println!("  chat <消息>     - 发送聊天消息");
        println!("  <任意消息>      - 直接输入消息会作为聊天发送");

        println!("{}", "\n⚙️  系统命令:");
        println!("  help            - 显示帮助");
        println!("  leave/exit/quit - 离开游戏");

        println!("{}", "=".repeat(40));
        print!("\n> ");
        io::stdout().flush().ok();
    }
}
