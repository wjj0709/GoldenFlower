# 新增功能说明
## 1. 排行榜系统
玩家积分、胜率、总游戏数、总盈利统计

支持查看前20名排行榜

数据持久化存储到 data/leaderboard.json

自动更新玩家统计数据

## 2. 房间系统
创建公开/私有房间（可设置密码）

查看房间列表及状态

房间人数限制和观战人数统计

房间信息实时更新

## 3. 断线重连
每个玩家生成唯一重连令牌

会话信息持久化存储到 data/sessions.json

30分钟内可重新连接

自动清理过期会话

## 4. 观战模式
观战者可观看游戏但不能参与

观战者可以聊天

观战者接收游戏状态更新

观战者人数不限

# 使用说明
服务器启动：

```bash
cargo run --release -- server --addr 0.0.0.0:8888
```

客户端连接：

```bash
# 普通连接
cargo run --release -- client --addr 127.0.0.1:8888 --name 玩家1
```

# 观战模式

```bash
cargo run --release -- client --addr 127.0.0.1:8888 --name 观众1 --spectate
```

# 自动加入房间

```bash
cargo run --release -- client --addr 127.0.0.1:8888 --name 玩家2 --room 房间ID
```

# 断线重连

```bash
cargo run --release -- client --addr 127.0.0.1:8888 --name 玩家1 --reconnect 令牌
```

客户端命令：

```bash
/rooms - 查看房间列表
/create 房间名 [密码] - 创建房间
/join 房间ID [密码] - 加入房间
/spectate 房间ID - 观战模式
/leaderboard - 查看排行榜
/reconnect 令牌 - 重新连接
/help - 显示所有命令
```