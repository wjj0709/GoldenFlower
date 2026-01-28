// 完整JS代码较长，这里展示核心的游戏状态管理和WebSocket连接部分
class PokerGame {
    constructor() {
        this.gameId = null;
        this.playerId = null;
        this.playerName = '';
        this.ws = null;
        this.gameState = null;
        this.myCards = [];
    }
    
    // 创建游戏
    async createGame() {
        const playerName = document.getElementById('playerName').value.trim();
        if (!playerName) {
            this.addLog('请输入昵称', 'error');
            return;
        }
        
        try {
            const response = await fetch('/api/create_game', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ 
                    player_name: playerName,
                    max_players: 6 
                })
            });
            
            const data = await response.json();
            this.gameId = data.game_id;
            this.playerId = data.player_id;
            this.playerName = playerName;
            
            this.addLog(`房间创建成功！房间号: ${this.gameId}`, 'success');
            this.connectWebSocket();
            this.showGameSection();
            
        } catch (error) {
            this.addLog('创建游戏失败: ' + error.message, 'error');
        }
    }
    
    // 连接WebSocket
    connectWebSocket() {
        if (!this.gameId || !this.playerId) return;
        
        const wsUrl = `ws://${window.location.host}/ws/${this.gameId}/${this.playerId}`;
        this.ws = new WebSocket(wsUrl);
        
        this.ws.onopen = () => {
            this.updateConnectionStatus(true);
            this.addLog('已连接到游戏服务器', 'success');
        };
        
        this.ws.onmessage = (event) => {
            const gameState = JSON.parse(event.data);
            this.updateGameState(gameState);
        };
        
        this.ws.onclose = () => {
            this.updateConnectionStatus(false);
            this.addLog('与服务器断开连接', 'error');
        };
    }
    
    // 更新游戏状态显示
    updateGameState(state) {
        this.gameState = state;
        
        // 更新底池
        document.getElementById('pot-amount').textContent = state.pot;
        
        // 更新玩家列表
        this.renderPlayers(state.players);
        
        // 更新状态面板
        this.updateStatusPanel(state);
        
        // 更新动作面板状态
        this.updateActionPanel(state);
    }
    
    // 执行玩家动作
    async playerAction(action, amount = 0) {
        if (!this.gameId || !this.playerId) return;
        
        let actionData = { action };
        if (action === 'raise') {
            amount = parseInt(document.getElementById('raiseAmount').value);
            if (isNaN(amount) || amount < 10) {
                this.addLog('加注额必须至少为10', 'error');
                return;
            }
            actionData.amount = amount;
        }
        
        try {
            const response = await fetch('/api/player_action', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    player_id: this.playerId,
                    game_id: this.gameId,
                    ...actionData
                })
            });
            
            const result = await response.json();
            if (result.success) {
                this.addLog(`已执行动作: ${action}`, 'success');
            } else {
                this.addLog(`动作失败: ${result.message}`, 'error');
            }
            
        } catch (error) {
            this.addLog('请求失败: ' + error.message, 'error');
        }
    }
    
    // 更多方法：joinGame, startGame, lookCards, renderPlayers等...
}

// 初始化游戏实例
const game = new PokerGame();

// 暴露全局函数供HTML按钮调用
window.createGame = () => game.createGame();
window.playerAction = (action) => game.playerAction(action);
window.lookCards = () => game.lookCards();