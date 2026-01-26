// src/client.rs
use crate::models::*;
use colored::*;
use serde_json;
use std::io::{self, Write};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use std::collections::HashMap;
use chrono::Local;

pub struct GameClient {
    player_id: String,
    player_name: String,
    reconnect_token: Option<String>,
    stream: Option<TcpStream>,
    server_addr: String,
    game_state: Option<ClientGameState>,
    current_room: Option<RoomInfo>,
    is_spectator: bool,
    command_history: Vec<String>,
    command_index: usize,
    leaderboard: Option<Vec<PlayerStats>>,
}

#[derive(Debug, Clone)]
struct ClientGameState {
    players: Vec<Player>,
    spectators: Vec<Player>,
    pot: u32,
    current_bet: u32,
    my_cards: Option<Vec<Card>>,
    round_phase: RoundPhase,
    dealer_index: usize,
    current_player_index: usize,
}

impl GameClient {
    pub fn new(player_name: String, server_addr: String) -> Self {
        Self {
            player_id: String::new(),
            player_name,
            reconnect_token: None,
            stream: None,
            server_addr,
            game_state: None,
            current_room: None,
            is_spectator: false,
            command_history: Vec::new(),
            command_index: 0,
            leaderboard: None,
        }
    }
    
    pub async fn connect(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        println!("连接服务器 {}...", self.server_addr);
        let stream = TcpStream::connect(&self.server_addr).await?;
        self.stream = Some(stream);
        println!("连接成功！");
        
        self.run().await
    }
    
    async fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let stream = self.stream.as_mut().unwrap();
        let (reader, writer) = stream.split();
        let mut writer = writer;
        
        // 创建通信通道
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        
        // 启动消息接收任务
        let mut reader_clone = BufReader::new(reader);
        let tx_clone = tx.clone();
        
        tokio::spawn(async move {
            let mut buffer = String::new();
            loop {
                buffer.clear();
                match reader_clone.read_line(&mut buffer).await {
                    Ok(0) => {
                        println!("{}", "连接断开".red());
                        break;
                    }
                    Ok(_) => {
                        if tx_clone.send(buffer.clone()).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        eprintln!("读取错误: {}", e);
                        break;
                    }
                }
            }
        });
        
        // 启动消息处理任务
        let player_name_clone = self.player_name.clone();
        let player_id_clone = self.player_id.clone();
        let reconnect_token_clone = self.reconnect_token.clone();
        let mut game_state = self.game_state.clone();
        let mut current_room = self.current_room.clone();
        let mut is_spectator = self.is_spectator;
        let mut leaderboard = self.leaderboard.clone();
        
        tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                if let Some((updated_state, updated_room, updated_spectator, updated_leaderboard)) = 
                    Self::handle_message(
                        &message, 
                        &player_name_clone, 
                        &player_id_clone, 
                        &reconnect_token_clone,
                        game_state.clone(),
                        current_room.clone(),
                        is_spectator,
                        leaderboard.clone(),
                    ) {
                    game_state = updated_state;
                    current_room = updated_room;
                    is_spectator = updated_spectator;
                    leaderboard = updated_leaderboard;
                }
            }
        });
        
        // 读取用户输入
        let mut buffer = String::new();
        let mut reader = BufReader::new(tokio::io::stdin());
        
        println!("\n{}", "=".repeat(50));
        println!("{}", "欢迎来到扎金花游戏！".green().bold());
        println!("{}", "=".repeat(50));
        
        loop {
            print!("> ");
            io::stdout().flush()?;
            buffer.clear();
            
            reader.read_line(&mut buffer).await?;
            let input = buffer.trim();
            
            if input.is_empty() {
                continue;
            }
            
            // 保存命令历史
            if !input.is_empty() && (self.command_history.is_empty() || self.command_history.last() != Some(&input.to_string())) {
                self.command_history.push(input.to_string());
                self.command_index = self.command_history.len();
            }
            
            // 处理特殊命令
            if input.starts_with('/') {
                self.handle_command(input, &mut writer).await?;
            } else if input.starts_with("!") {
                self.handle_quick_command(input, &mut writer).await?;
            } else {
                // 普通消息或游戏命令
                if self.current_room.is_some() {
                    if let Some(action) = Self::parse_game_command(input) {
                        // 游戏命令
                        let msg_json = serde_json::to_string(&action)?;
                        writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
                    } else {
                        // 聊天消息
                        let msg = GameMessage::ChatMessage {
                            from: self.player_name.clone(),
                            message: input.to_string(),
                            is_spectator: self.is_spectator,
                        };
                        let msg_json = serde_json::to_string(&msg)?;
                        writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
                    }
                } else {
                    println!("{}", "请先加入房间！".yellow());
                }
            }
        }
    }
    
    async fn handle_command(
        &mut self,
        input: &str,
        writer: &mut tokio::io::WriteHalf<TcpStream>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let parts: Vec<&str> = input.split_whitespace().collect();
        
        match parts[0] {
            "/help" => self.print_help(),
            "/rooms" | "/list" => {
                writer.write_all(b"/list\n").await?;
            }
            "/create" => {
                if parts.len() < 2 {
                    println!("用法: /create <房间名> [密码]");
                } else {
                    writer.write_all(format!("{}\n", input).as_bytes()).await?;
                }
            }
            "/join" => {
                if parts.len() < 2 {
                    println!("用法: /join <房间ID或名称> [密码]");
                } else {
                    writer.write_all(format!("{}\n", input).as_bytes()).await?;
                }
            }
            "/spectate" => {
                if parts.len() < 2 {
                    println!("用法: /spectate <房间ID>");
                } else {
                    writer.write_all(format!("{}\n", input).as_bytes()).await?;
                }
            }
            "/leave" => {
                writer.write_all(b"/leave\n").await?;
                self.current_room = None;
                self.game_state = None;
                println!("已离开房间");
            }
            "/leaderboard" => {
                writer.write_all(b"/leaderboard\n").await?;
            }
            "/stats" => {
                self.show_player_stats();
            }
            "/players" => {
                self.show_room_players();
            }
            "/spectators" => {
                self.show_room_spectators();
            }
            "/room" => {
                self.show_room_info();
            }
            "/reconnect" => {
                if let Some(token) = &self.reconnect_token {
                    println!("使用令牌重新连接: {}", token);
                    writer.write_all(format!("/reconnect {}\n", token).as_bytes()).await?;
                } else {
                    println!("没有可用的重连令牌");
                }
            }
            "/quit" | "/exit" => {
                println!("退出游戏...");
                std::process::exit(0);
            }
            "/history" => {
                self.show_command_history();
            }
            "/clear" => {
                print!("{}[2J", 27 as char); // 清屏
                print!("{}[H", 27 as char);  // 移动光标到左上角
            }
            _ => {
                println!("未知命令，输入 /help 查看帮助");
            }
        }
        
        Ok(())
    }
    
    async fn handle_quick_command(
        &self,
        input: &str,
        writer: &mut tokio::io::WriteHalf<TcpStream>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match input {
            "!fold" => {
                let action = BetAction::Fold;
                let msg_json = serde_json::to_string(&action)?;
                writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
            }
            "!call" => {
                let action = BetAction::Call;
                let msg_json = serde_json::to_string(&action)?;
                writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
            }
            "!check" => {
                let action = BetAction::Check;
                let msg_json = serde_json::to_string(&action)?;
                writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
            }
            "!allin" => {
                let action = BetAction::AllIn;
                let msg_json = serde_json::to_string(&action)?;
                writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
            }
            _ => {
                if input.starts_with("!raise ") {
                    let amount = &input[7..];
                    if let Ok(amount) = amount.parse::<u32>() {
                        let action = BetAction::Raise(amount);
                        let msg_json = serde_json::to_string(&action)?;
                        writer.write_all(format!("{}\n", msg_json).as_bytes()).await?;
                    } else {
                        println!("用法: !raise <金额>");
                    }
                } else {
                    println!("未知快捷命令");
                }
            }
        }
        
        Ok(())
    }
    
    fn handle_message(
        message: &str,
        player_name: &str,
        player_id: &str,
        reconnect_token: &Option<String>,
        mut game_state: Option<ClientGameState>,
        mut current_room: Option<RoomInfo>,
        mut is_spectator: bool,
        mut leaderboard: Option<Vec<PlayerStats>>,
    ) -> Option<(Option<ClientGameState>, Option<RoomInfo>, bool, Option<Vec<PlayerStats>>)> {
        if let Ok(msg) = serde_json::from_str::<GameMessage>(message.trim()) {
            match msg {
                GameMessage::Welcome { player_id: id, player_name: name, reconnect_token: token } => {
                    println!("{} 欢迎 {}！", "🎉".green(), name.green());
                    if let Some(token) = token {
                        println!("{} 重连令牌: {}", "🔑".yellow(), token);
                        println!("断线后可以使用 /reconnect {} 重新连接", token);
                    }
                    
                    // 更新客户端状态
                    let mut updated = false;
                    if *player_id != id {
                        updated = true;
                    }
                    if updated {
                        // 返回更新后的状态
                        return Some((game_state, current_room, is_spectator, leaderboard));
                    }
                }
                GameMessage::RoomJoined { room, player_type } => {
                    println!("{} 加入房间: {}", "🚪".green(), room.name.green());
                    println!("房间ID: {}", &room.id[..8]);
                    println!("玩家: {}/{}", room.player_count, room.max_players);
                    println!("观战者: {}", room.spectator_count);
                    
                    current_room = Some(room);
                    is_spectator = matches!(player_type, PlayerType::Spectator);
                    
                    if is_spectator {
                        println!("{} 您正在观战模式", "👀".yellow());
                    } else {
                        println!("{} 您正在游戏模式", "🎮".green());
                    }
                }
                GameMessage::RoomList { rooms } => {
                    Self::display_room_list(&rooms);
                }
                GameMessage::Leaderboard { players, refresh_time } => {
                    Self::display_leaderboard(&players, refresh_time);
                    leaderboard = Some(players);
                }
                GameMessage::GameState { players, pot, current_bet, spectators_count } => {
                    // 更新游戏状态
                    game_state = Some(ClientGameState {
                        players: players.clone(),
                        spectators: Vec::new(), // 观战者列表需要单独处理
                        pot,
                        current_bet,
                        my_cards: game_state.and_then(|s| s.my_cards),
                        round_phase: RoundPhase::Betting, // 假设在下注阶段
                        dealer_index: 0,
                        current_player_index: 0,
                    });
                    
                    // 显示游戏状态
                    Self::display_game_state(&players, pot, current_bet, spectators_count, player_name);
                }
                GameMessage::DealCards { cards, player_id: target_player_id } => {
                    if target_player_id == *player_id {
                        println!("\n{}", "=".repeat(50));
                        println!("{}", "您的牌：".yellow().bold());
                        for (i, card) in cards.iter().enumerate() {
                            let color = match card.suit {
                                Suit::Heart | Suit::Diamond => Color::Red,
                                _ => Color::White,
                            };
                            print!("{} ", card.to_string().color(color));
                            if i < cards.len() - 1 {
                                print!("| ");
                            }
                        }
                        println!();
                        
                        // 分析牌型
                        if cards.len() == 3 {
                            let hand = Hand::new(cards.clone());
                            println!("牌型: {}", hand.hand_type.to_string().cyan());
                        }
                        
                        println!("{}", "=".repeat(50));
                        
                        // 更新游戏状态中的手牌
                        if let Some(state) = &mut game_state {
                            state.my_cards = Some(cards);
                        }
                    }
                }
                GameMessage::BetRoundStart { current_player, min_bet } => {
                    if current_player == *player_id {
                        println!("\n{}", "=".repeat(40));
                        println!("{} 轮到您下注！", "⏰".yellow().bold());
                        println!("最小下注: {}", min_bet);
                        println!("{}", "=".repeat(40));
                        println!("命令: !call, !fold, !raise <金额>, !check, !allin");
                    } else {
                        println!("\n{} 轮到 {} 下注，最小下注: {}", 
                            "⏰".yellow(), current_player.yellow(), min_bet);
                    }
                }
                GameMessage::BetAction { player_id: action_player_id, action } => {
                    let action_str = match action {
                        BetAction::Fold => format!("{} 弃牌", "✋".red()),
                        BetAction::Call => format!("{} 跟注", "✅".yellow()),
                        BetAction::Raise(amount) => format!("{} 加注 {}", "⬆️".green(), amount),
                        BetAction::Check => format!("{} 过牌", "👌".blue()),
                        BetAction::AllIn => format!("{} 全下", "🔥".purple()),
                    };
                    
                    if action_player_id == *player_id {
                        println!("{} 您 {}", "💪".cyan(), action_str);
                    } else {
                        println!("玩家 {} {}", action_player_id, action_str);
                    }
                }
                GameMessage::GameResult { winner_id, pot, hand, profit } => {
                    Self::display_game_result(&winner_id, pot, &hand, profit, player_name);
                }
                GameMessage::ChatMessage { from, message, is_spectator: sender_is_spectator } => {
                    let timestamp = Local::now().format("%H:%M:%S");
                    let prefix = if sender_is_spectator {
                        format!("[观] {}", from).cyan()
                    } else {
                        from.green()
                    };
                    
                    if from != *player_name {
                        println!("[{}] {}: {}", timestamp, prefix, message);
                    }
                }
                GameMessage::PlayerJoined { player_id: joined_id, player_name: joined_name, is_spectator: joined_is_spectator } => {
                    if joined_id != *player_id {
                        let role = if joined_is_spectator { "观战者" } else { "玩家" };
                        let emoji = if joined_is_spectator { "👀" } else { "🎮" };
                        println!("{} {} {} 加入了游戏", emoji, joined_name.green(), role);
                    }
                }
                GameMessage::PlayerLeft { player_id: left_id, reason } => {
                    println!("{} 玩家离开了游戏 ({})", "👋".yellow(), reason);
                }
                GameMessage::PlayerReconnected { player_id: reconnected_id, player_name: reconnected_name } => {
                    println!("{} 玩家 {} 重新连接", "🔁".green(), reconnected_name.green());
                }
                GameMessage::SpectatorJoined { spectator_id, spectator_name } => {
                    println!("{} 观战者 {} 加入观战", "👀".blue(), spectator_name.cyan());
                }
                GameMessage::SpectatorLeft { spectator_id } => {
                    println!("{} 观战者离开", "👋".blue());
                }
                GameMessage::Error { message, code } => {
                    println!("{} 错误[{}]: {}", "❌".red(), format!("{:?}", code).yellow(), message.red());
                }
                _ => {}
            }
        } else if !message.trim().is_empty() {
            println!("服务器: {}", message.trim());
        }
        
        Some((game_state, current_room, is_spectator, leaderboard))
    }
    
    fn display_room_list(rooms: &[RoomInfo]) {
        if rooms.is_empty() {
            println!("当前没有房间。");
            return;
        }
        
        println!("\n{}", "房间列表:".yellow().bold());
        println!("{:<8} {:<20} {:<6} {:<6} {:<8} {:<10}", 
            "ID", "名称", "玩家", "观战", "状态", "创建时间");
        println!("{}", "-".repeat(70));
        
        for room in rooms {
            let room_id_short = &room.id[..8];
            let status = if room.is_playing { "游戏中" } else { "等待中" };
            let privacy = if room.is_private { "私有" } else { "公开" };
            let created = room.created_at.format("%m-%d %H:%M").to_string();
            
            println!("{:<8} {:<20} {:<6} {:<6} {:<8} {:<10}",
                room_id_short,
                &room.name,
                room.player_count,
                room.spectator_count,
                status,
                created
            );
        }
    }
    
    fn display_leaderboard(players: &[PlayerStats], refresh_time: DateTime<Utc>) {
        println!("\n{}", "排行榜:".yellow().bold());
        println!("更新时间: {}", refresh_time.format("%Y-%m-%d %H:%M:%S"));
        println!("{:<4} {:<20} {:<8} {:<8} {:<10} {:<12}", 
            "排名", "玩家", "游戏数", "胜场", "胜率", "总盈利");
        println!("{}", "-".repeat(70));
        
        for player in players {
            let profit_str = if player.total_profit >= 0 {
                format!("+{}", player.total_profit)
            } else {
                player.total_profit.to_string()
            };
            
            let win_rate = format!("{:.1}%", player.win_rate);
            
            println!("{:<4} {:<20} {:<8} {:<8} {:<10} {:<12}",
                player.rank,
                &player.name,
                player.total_games,
                player.total_wins,
                win_rate,
                profit_str
            );
        }
    }
    
    fn display_game_state(
        players: &[Player],
        pot: u32,
        current_bet: u32,
        spectators_count: usize,
        current_player_name: &str,
    ) {
        println!("\n{}", "游戏状态:".yellow().bold());
        println!("彩池: {}", pot.to_string().green());
        println!("当前下注: {}", current_bet.to_string().yellow());
        println!("观战者: {}", spectators_count.to_string().blue());
        println!("\n{}", "玩家列表:".yellow().bold());
        
        for (i, player) in players.iter().enumerate() {
            let status = if player.is_folded {
                "弃牌".red()
            } else if player.is_all_in {
                "全下".purple()
            } else {
                "游戏中".green()
            };
            
            let is_current = if player.name == current_player_name {
                " (您)".cyan()
            } else {
                ""
            };
            
            let chips_str = format!("{}", player.chips).green();
            let bet_str = format!("{}", player.current_bet).yellow();
            
            println!("  {}{} - 筹码: {} - 下注: {} - {}", 
                player.name, is_current, chips_str, bet_str, status);
        }
    }
    
    fn display_game_result(
        winner_id: &str,
        pot: u32,
        hand: &Hand,
        profit: i64,
        current_player_name: &str,
    ) {
        println!("\n{}", "=".repeat(50));
        println!("{}", "🎉 游戏结果 🎉".green().bold());
        println!("赢家: {}", winner_id.yellow());
        println!("牌型: {}", hand.hand_type.to_string().cyan());
        println!("彩池: {}", pot.to_string().green());
        
        let profit_str = if profit >= 0 {
            format!("+{}", profit).green()
        } else {
            format!("{}", profit).red()
        };
        
        if winner_id == current_player_name {
            println!("您的盈利: {}", profit_str);
        }
        
        print!("获胜手牌: ");
        for card in &hand.cards {
            let color = match card.suit {
                Suit::Heart | Suit::Diamond => Color::Red,
                _ => Color::White,
            };
            print!("{} ", card.to_string().color(color));
        }
        println!();
        println!("{}", "=".repeat(50));
    }
    
    fn print_help(&self) {
        println!("\n{}", "命令帮助:".yellow().bold());
        println!("{}", "房间命令:".green());
        println!("  /rooms 或 /list    - 查看房间列表");
        println!("  /create <房间名> [密码] - 创建房间");
        println!("  /join <房间ID或名称> [密码] - 加入房间");
        println!("  /spectate <房间ID> - 观战模式");
        println!("  /leave             - 离开房间");
        println!("  /room              - 查看房间信息");
        
        println!("\n{}", "游戏命令:".green());
        println!("  !fold              - 弃牌");
        println!("  !call              - 跟注");
        println!("  !check             - 过牌");
        println!("  !allin             - 全下");
        println!("  !raise <金额>      - 加注");
        
        println!("\n{}", "信息命令:".green());
        println!("  /leaderboard       - 查看排行榜");
        println!("  /stats             - 查看个人统计");
        println!("  /players           - 查看房间玩家");
        println!("  /spectators        - 查看观战者");
        println!("  /history           - 查看命令历史");
        
        println!("\n{}", "系统命令:".green());
        println!("  /reconnect         - 重新连接");
        println!("  /help              - 显示此帮助");
        println!("  /clear             - 清屏");
        println!("  /quit 或 /exit     - 退出游戏");
        
        println!("\n{}", "聊天:".green());
        println!("  直接输入文字发送聊天消息");
        println!("  (观战者可以聊天，但不能参与游戏)");
    }
    
    fn show_player_stats(&self) {
        // 这里需要从服务器获取统计数据
        println!("个人统计功能需要从服务器获取数据");
        println!("请使用 /leaderboard 查看排行榜");
    }
    
    fn show_room_players(&self) {
        if let Some(state) = &self.game_state {
            println!("\n{}", "房间玩家:".yellow().bold());
            for player in &state.players {
                let status = if player.is_spectator {
                    "观战".blue()
                } else if player.is_folded {
                    "弃牌".red()
                } else if player.is_all_in {
                    "全下".purple()
                } else {
                    "游戏中".green()
                };
                
                println!("  {} - 筹码: {} - {}", 
                    player.name, player.chips, status);
            }
        } else {
            println!("当前不在房间中");
        }
    }
    
    fn show_room_spectators(&self) {
        if let Some(state) = &self.game_state {
            println!("\n{}", "房间观战者:".yellow().bold());
            for spectator in &state.spectators {
                println!("  {}", spectator.name.cyan());
            }
        } else {
            println!("当前不在房间中");
        }
    }
    
    fn show_room_info(&self) {
        if let Some(room) = &self.current_room {
            println!("\n{}", "房间信息:".yellow().bold());
            println!("名称: {}", room.name.green());
            println!("ID: {}", &room.id[..8]);
            println!("玩家: {}/{}", room.player_count, room.max_players);
            println!("观战者: {}", room.spectator_count);
            println!("状态: {}", if room.is_playing { "游戏中" } else { "等待中" });
            println!("创建时间: {}", room.created_at.format("%Y-%m-%d %H:%M:%S"));
        } else {
            println!("当前不在房间中");
        }
    }
    
    fn show_command_history(&self) {
        if self.command_history.is_empty() {
            println!("命令历史为空");
            return;
        }
        
        println!("\n{}", "命令历史:".yellow().bold());
        for (i, cmd) in self.command_history.iter().enumerate() {
            println!("  {}: {}", i + 1, cmd);
        }
    }
    
    fn parse_game_command(cmd: &str) -> Option<BetAction> {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        
        if parts.is_empty() {
            return None;
        }
        
        match parts[0].to_lowercase().as_str() {
            "fold" => Some(BetAction::Fold),
            "call" => Some(BetAction::Call),
            "check" => Some(BetAction::Check),
            "allin" => Some(BetAction::AllIn),
            "raise" => {
                if parts.len() == 2 {
                    if let Ok(amount) = parts[1].parse::<u32>() {
                        return Some(BetAction::Raise(amount));
                    }
                }
                println!("用法: raise <金额>");
                None
            }
            _ => None,
        }
    }
}