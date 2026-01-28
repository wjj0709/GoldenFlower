use crate::protocol::messages::*;
use crate::game::game_logic::GameLogic;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::io::{AsyncBufReadExt, BufReader, AsyncWriteExt};
use std::collections::HashMap;
use std::sync::Arc;
use anyhow::{Result, Context};
use log::{info, warn, error};

// 玩家连接信息
#[derive(Debug)]
struct PlayerConnection {
    sender: mpsc::Sender<ServerMessage>,
    name: String,
    is_connected: bool,
}

pub struct GameServer {
    game_logic: Arc<Mutex<GameLogic>>,
    player_connections: Arc<RwLock<HashMap<u32, PlayerConnection>>>,
    next_player_id: u32,
    broadcast_tx: mpsc::Sender<BroadcastMessage>,
}

// 广播消息类型
#[derive(Debug)]
enum BroadcastMessage {
    Message(ServerMessage),
    MessageTo(u32, ServerMessage),
    PlayerJoined(u32, String),
    PlayerLeft(u32),
    GameStarted,
}

impl GameServer {
    pub fn new() -> Self {
        let (broadcast_tx, broadcast_rx) = mpsc::channel(100);

        let server = GameServer {
            game_logic: Arc::new(Mutex::new(GameLogic::new(1000))),
            player_connections: Arc::new(RwLock::new(HashMap::new())),
            next_player_id: 1,
            broadcast_tx,
        };

        // 启动广播任务
        let connections_clone = server.player_connections.clone();
        tokio::spawn(run_broadcaster(broadcast_rx, connections_clone));

        server
    }

    pub async fn start(&mut self, address: &str) -> Result<()> {
        let listener = TcpListener::bind(address).await
            .with_context(|| format!("无法绑定到地址 {}", address))?;

        println!("服务器启动在 {}", address);
        println!("最小玩家数: 2人");
        println!("最大玩家数: 17人");
        println!("初始筹码: 1000");

        loop {
            match listener.accept().await {
                Ok((socket, addr)) => {
                    println!("新的连接: {}", addr);

                    let player_id = self.next_player_id;
                    self.next_player_id += 1;

                    let game_logic = self.game_logic.clone();
                    let player_connections = self.player_connections.clone();
                    let broadcast_tx = self.broadcast_tx.clone();

                    tokio::spawn(async move {
                        if let Err(e) = Self::handle_client(
                            socket,
                            player_id,
                            game_logic,
                            player_connections,
                            broadcast_tx,
                        ).await {
                            error!("客户端 {} 处理错误: {}", player_id, e);
                        }
                    });
                }
                Err(e) => {
                    error!("接受连接失败: {}", e);
                }
            }
        }
    }

    async fn handle_client(
        socket: TcpStream,
        player_id: u32,
        game_logic: Arc<Mutex<GameLogic>>,
        player_connections: Arc<RwLock<HashMap<u32, PlayerConnection>>>,
        broadcast_tx: mpsc::Sender<BroadcastMessage>,
    ) -> Result<()> {
        let (read_half, write_half) = socket.into_split();
        let mut reader = BufReader::new(read_half);
        let mut writer = write_half;
        let mut line = String::new();

        // 创建消息通道
        let (tx, mut rx) = mpsc::channel(100);

        // 启动消息发送任务
        let writer_task = tokio::spawn(async move {
            while let Some(message) = rx.recv().await {
                if let Ok(json) = serde_json::to_string(&message) {
                    if writer.write_all(format!("{}\n", json).as_bytes()).await.is_err() {
                        break;
                    }
                }
            }
        });

        // 处理客户端消息
        loop {
            tokio::select! {
                result = reader.read_line(&mut line) => {
                    match result {
                        Ok(0) => {
                            println!("客户端 {} 断开连接", player_id);
                            break;
                        }
                        Ok(_) => {
                            if let Err(e) = Self::process_client_message(
                                &line,
                                player_id,
                                &game_logic,
                                &player_connections,
                                &broadcast_tx,
                                &tx,
                            ).await {
                                warn!("处理消息失败: {}", e);
                                let error_msg = ServerMessage::Error(e.to_string());
                                let _ = tx.send(error_msg).await;
                            }
                            line.clear();
                        }
                        Err(e) => {
                            error!("读取数据失败: {}", e);
                            break;
                        }
                    }
                }
                
                // 检查写入任务是否结束
                _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                    if writer_task.is_finished() {
                        println!("客户端 {} 写入任务结束", player_id);
                        break;
                    }
                }
            }
        }

        // 清理玩家连接
        Self::cleanup_player(player_id, &game_logic, &player_connections, &broadcast_tx).await;

        Ok(())
    }

    async fn process_client_message(
        line: &str,
        player_id: u32,
        game_logic: &Arc<Mutex<GameLogic>>,
        player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
        broadcast_tx: &mpsc::Sender<BroadcastMessage>,
        player_tx: &mpsc::Sender<ServerMessage>,
    ) -> Result<()> {
        let msg: ClientMessage = serde_json::from_str(line)
            .with_context(|| format!("解析消息失败: {}", line))?;

        match msg {
            ClientMessage::Join { name } => {
                println!("玩家 {} 加入游戏，名称: {}", player_id, name);

                // 检查名称是否重复
                let connections = player_connections.read().await;
                let name_exists = connections.values()
                    .any(|conn| conn.name == name && conn.is_connected);

                if name_exists {
                    return Err(anyhow::anyhow!("名称 '{}' 已被使用", name));
                }
                drop(connections);

                // 添加玩家到游戏逻辑
                let mut game = game_logic.lock().await;
                if let Err(e) = game.add_player(player_id, name.clone()) {
                    return Err(anyhow::anyhow!("添加玩家失败: {}", e));
                }

                // 添加到连接列表
                let mut connections = player_connections.write().await;
                connections.insert(player_id, PlayerConnection {
                    sender: player_tx.clone(),
                    name: name.clone(),
                    is_connected: true,
                });
                drop(connections);

                // 发送欢迎消息
                let players_info = Self::get_players_info(game_logic).await;
                let welcome_msg = ServerMessage::Welcome {
                    player_id,
                    players: players_info,
                };
                player_tx.send(welcome_msg).await
                    .context("发送欢迎消息失败")?;

                // 广播玩家加入消息
                broadcast_tx.send(BroadcastMessage::PlayerJoined(player_id, name.clone()))
                    .await
                    .context("广播玩家加入消息失败")?;

                println!("玩家 {} ({}) 成功加入游戏", player_id, name);
            }

            ClientMessage::Ready => {
                println!("玩家 {} 准备就绪", player_id);

                let mut game = game_logic.lock().await;
                if let Some(player) = game.players.get_mut(&player_id) {
                    player.is_ready = true;
                    player.is_active = true;
                }
                drop(game);

                // 广播玩家准备状态
                let players_info = Self::get_players_info(game_logic).await;
                let player_joined_msg = ServerMessage::PlayerJoined(PlayerInfo {
                    id: player_id,
                    name: Self::get_player_name(player_id, player_connections).await
                        .unwrap_or_else(|| "未知玩家".to_string()),
                    chips: 1000,
                    is_ready: true,
                    is_active: true,
                });

                broadcast_tx.send(BroadcastMessage::Message(player_joined_msg))
                    .await
                    .context("广播玩家准备消息失败")?;

                // 检查是否可以开始游戏
                Self::check_and_start_game(game_logic, player_connections, broadcast_tx).await?;
            }

            ClientMessage::Action(action) => {
                println!("玩家 {} 执行动作: {:?}", player_id, action);

                let mut game = game_logic.lock().await;
                if let Err(e) = game.process_action(player_id, action.clone()) {
                    return Err(anyhow::anyhow!("执行动作失败: {}", e));
                }

                // 广播玩家动作
                let action_msg = ServerMessage::PlayerAction {
                    player_id,
                    action,
                    pot: game.pot,
                };

                broadcast_tx.send(BroadcastMessage::Message(action_msg))
                    .await
                    .context("广播玩家动作失败")?;

                // 发送回合信息给下一个玩家
                if let Some(next_player_id) = game.current_player {
                    let turn_msg = ServerMessage::Turn {
                        player_id: next_player_id,
                        min_bet: game.current_bet,
                        time_limit: 30,
                    };

                    broadcast_tx.send(BroadcastMessage::MessageTo(next_player_id, turn_msg))
                        .await
                        .context("发送回合信息失败")?;
                }

                // 检查游戏是否结束
                if game.game_state == GameState::Showdown {
                    Self::handle_showdown(&game, broadcast_tx).await?;
                }
            }

            ClientMessage::Chat(message) => {
                let name = Self::get_player_name(player_id, player_connections).await
                    .unwrap_or_else(|| format!("玩家{}", player_id));

                println!("聊天 - {}: {}", name, message);

                let chat_msg = ServerMessage::Chat {
                    player_id,
                    message,
                };

                broadcast_tx.send(BroadcastMessage::Message(chat_msg))
                    .await
                    .context("广播聊天消息失败")?;
            }

            ClientMessage::Leave => {
                println!("玩家 {} 离开游戏", player_id);
                return Err(anyhow::anyhow!("玩家主动离开"));
            }
        }

        Ok(())
    }

    async fn check_and_start_game(
        game_logic: &Arc<Mutex<GameLogic>>,
        player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
        broadcast_tx: &mpsc::Sender<BroadcastMessage>,
    ) -> Result<()> {
        let game = game_logic.lock().await;

        // 检查玩家数量
        let ready_players: Vec<u32> = game.players.values()
            .filter(|p| p.is_ready)
            .map(|p| p.id)
            .collect();

        if ready_players.len() < 2 {
            println!("等待更多玩家加入... (当前就绪: {}/2)", ready_players.len());
            return Ok(());
        }

        if ready_players.len() > 17 {
            return Err(anyhow::anyhow!("玩家数量超过限制"));
        }

        // 检查所有玩家是否都准备就绪
        let total_players = game.players.len();
        if ready_players.len() == total_players && total_players >= 2 {
            println!("所有玩家准备就绪，开始游戏！");
            println!("玩家数量: {}", total_players);

            drop(game); // 释放锁

            // 开始游戏
            Self::start_game_logic(game_logic, player_connections, broadcast_tx).await?;
        } else {
            println!("等待所有玩家准备... (就绪: {}/{})", ready_players.len(), total_players);
        }

        Ok(())
    }

    async fn start_game_logic(
        game_logic: &Arc<Mutex<GameLogic>>,
        player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
        broadcast_tx: &mpsc::Sender<BroadcastMessage>,
    ) -> Result<()> {
        println!("开始游戏逻辑...");

        let mut game = game_logic.lock().await;

        // 启动游戏
        if let Err(e) = game.start_game() {
            return Err(anyhow::anyhow!("启动游戏失败: {}", e));
        }

        // 广播游戏状态变化
        broadcast_tx.send(BroadcastMessage::Message(
            ServerMessage::GameStateChanged(GameState::Dealing)
        )).await?;

        println!("游戏状态: Dealing");

        // 发送发牌消息给每个玩家
        let connections = player_connections.read().await;

        for (player_id, player) in &game.players {
            if let Some(conn) = connections.get(player_id) {
                let cards = player.get_hand_strings();
                let deal_msg = ServerMessage::DealCards {
                    cards,
                    pot: game.pot,
                };

                // 发送给玩家
                if conn.sender.send(deal_msg).await.is_err() {
                    warn!("发送发牌消息给玩家 {} 失败", player_id);
                }
            }
        }

        // 广播当前底池
        let pot_msg = ServerMessage::PlayerAction {
            player_id: 0,
            action: PlayerAction::Check,
            pot: game.pot,
        };

        broadcast_tx.send(BroadcastMessage::Message(pot_msg)).await?;

        // 设置游戏状态为 PreFlop
        game.game_state = GameState::PreFlop;

        // 广播状态变化
        broadcast_tx.send(BroadcastMessage::Message(
            ServerMessage::GameStateChanged(GameState::PreFlop)
        )).await?;

        println!("游戏状态: PreFlop");

        // 发送第一个玩家的回合信息
        if let Some(first_player_id) = game.current_player {
            let turn_msg = ServerMessage::Turn {
                player_id: first_player_id,
                min_bet: game.current_bet,
                time_limit: 30,
            };

            broadcast_tx.send(BroadcastMessage::MessageTo(first_player_id, turn_msg)).await?;

            println!("第一个回合玩家: {}", first_player_id);
        }

        Ok(())
    }

    async fn handle_showdown(
        game: &GameLogic,
        broadcast_tx: &mpsc::Sender<BroadcastMessage>,
    ) -> Result<()> {
        println!("进入摊牌阶段");

        // 广播摊牌状态
        broadcast_tx.send(BroadcastMessage::Message(
            ServerMessage::GameStateChanged(GameState::Showdown)
        )).await?;

        // 获取并发送结果
        let results = game.get_player_results();
        let showdown_msg = ServerMessage::Showdown { results };

        broadcast_tx.send(BroadcastMessage::Message(showdown_msg)).await?;

        // 确定赢家并广播
        let active_players = game.get_active_players();
        if active_players.len() == 1 {
            let winner_id = active_players[0];
            let winner_msg = ServerMessage::Winner {
                player_id: winner_id,
                amount: game.pot,
            };

            broadcast_tx.send(BroadcastMessage::Message(winner_msg)).await?;
            println!("赢家: {}", winner_id);
        }

        // 广播游戏结束
        broadcast_tx.send(BroadcastMessage::Message(
            ServerMessage::GameStateChanged(GameState::Finished)
        )).await?;

        println!("游戏结束");

        Ok(())
    }

    async fn cleanup_player(
        player_id: u32,
        game_logic: &Arc<Mutex<GameLogic>>,
        player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
        broadcast_tx: &mpsc::Sender<BroadcastMessage>,
    ) {
        println!("清理玩家 {} 资源", player_id);

        // 从游戏逻辑中移除玩家
        let mut game = game_logic.lock().await;
        game.remove_player(player_id);
        drop(game);

        // 从连接列表中移除
        let mut connections = player_connections.write().await;
        connections.remove(&player_id);
        drop(connections);

        // 广播玩家离开
        let _ = broadcast_tx.send(BroadcastMessage::PlayerLeft(player_id)).await;

        println!("玩家 {} 已清理", player_id);
    }

    async fn get_players_info(game_logic: &Arc<Mutex<GameLogic>>) -> Vec<PlayerInfo> {
        let game = game_logic.lock().await;
        game.players.values()
            .map(|p| PlayerInfo {
                id: p.id,
                name: p.name.clone(),
                chips: p.chips,
                is_ready: p.is_ready,
                is_active: p.is_active,
            })
            .collect()
    }

    async fn get_player_name(
        player_id: u32,
        player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
    ) -> Option<String> {
        let connections = player_connections.read().await;
        connections.get(&player_id).map(|conn| conn.name.clone())
    }
}

// 广播器任务
async fn run_broadcaster(
    mut broadcast_rx: mpsc::Receiver<BroadcastMessage>,
    player_connections: Arc<RwLock<HashMap<u32, PlayerConnection>>>,
) {
    println!("广播器启动");

    while let Some(message) = broadcast_rx.recv().await {
        match message {
            BroadcastMessage::Message(msg) => {
                // 广播给所有玩家
                broadcast_to_all(&msg, &player_connections).await;
            }
            BroadcastMessage::MessageTo(player_id, msg) => {
                // 发送给特定玩家
                send_to_player(player_id, &msg, &player_connections).await;
            }
            BroadcastMessage::PlayerJoined(player_id, name) => {
                // 创建玩家加入消息并广播
                let player_info = PlayerInfo {
                    id: player_id,
                    name,
                    chips: 1000,
                    is_ready: false,
                    is_active: true,
                };
                let msg = ServerMessage::PlayerJoined(player_info);
                broadcast_to_all(&msg, &player_connections).await;
            }
            BroadcastMessage::PlayerLeft(player_id) => {
                // 广播玩家离开
                let msg = ServerMessage::PlayerLeft(player_id);
                broadcast_to_all(&msg, &player_connections).await;
            }
            BroadcastMessage::GameStarted => {
                // 游戏开始通知
                let msg = ServerMessage::GameStateChanged(GameState::Ready);
                broadcast_to_all(&msg, &player_connections).await;
            }
        }
    }

    println!("广播器停止");
}

async fn broadcast_to_all(
    msg: &ServerMessage,
    player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
) {
    let connections = player_connections.read().await;

    for (player_id, conn) in connections.iter() {
        if conn.is_connected {
            if let Ok(json) = serde_json::to_string(msg) {
                let _ = conn.sender.send(msg.clone()).await;
            }
        }
    }
}

async fn send_to_player(
    player_id: u32,
    msg: &ServerMessage,
    player_connections: &Arc<RwLock<HashMap<u32, PlayerConnection>>>,
) {
    let connections = player_connections.read().await;

    if let Some(conn) = connections.get(&player_id) {
        if conn.is_connected {
            let _ = conn.sender.send(msg.clone()).await;
        }
    }
}