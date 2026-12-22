//! RMMZ 地图事件与动作语义模拟：
//! - test.js `saySth` 开头：每 500ms 让 NPC 朝事件 7 移动一次，最多 25 次；
//! - `next_action` 存在时：`$gamePlayer.requestBalloon(3)`（音符）；
//! - 其余 RMMZ API 注释：moveStraight(2/4/6/8)、jump(0,0)、requestBalloon(1..10)、moveTowardCharacter。
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon { pub id: u8, pub target_is_player: bool, pub ttl: u32 }

#[derive(Clone, Debug)]
pub struct Sim {
    pub npc_x: i32, pub npc_y: i32,
    pub target_x: i32, pub target_y: i32,
    pub player_x: i32, pub player_y: i32,
    pub move_ticks_left: u32, pub move_ticks_total: u32,
    pub jump_ttl: u32,
    pub balloons: Vec<Balloon>,
    pub npc_message: String,
    pub active_action: String,
    pub action_ttl: u32,
    pub log: Vec<String>,
    pub say_count: u32,
}

pub const BALLOON_NAMES: [(&str, &str); 10] = [
    ("1", "惊讶"), ("2", "问号"), ("3", "音符"), ("4", "心形"), ("5", "生气"),
    ("6", "流汗"), ("7", "纠结"), ("8", "沉默"), ("9", "灯泡"), ("10", "呼呼"),
];

pub fn balloon_glyph(id: u8) -> &'static str {
    match id { 1 => "！", 2 => "？", 3 => "♪", 4 => "♥", 5 => "怒", 6 => "汗", 7 => "…", 8 => "…", 9 => "灯", 10 => "Zz", _ => "？" }
}

impl Sim {
    pub fn new() -> Sim {
        let mut s = Sim {
            npc_x: 2, npc_y: 5, target_x: 8, target_y: 3, player_x: 5, player_y: 6,
            move_ticks_left: 0, move_ticks_total: 25, jump_ttl: 0, balloons: Vec::new(),
            npc_message: String::new(), active_action: String::new(), action_ttl: 0, log: Vec::new(), say_count: 0,
        };
        s.push_log("场景就绪：NPC 位于 (2,5)，事件 7 位于 (8,3)，玩家位于 (5,6)");
        s
    }
    pub fn push_log(&mut self, msg: &str) {
        self.log.push(msg.to_string());
        if self.log.len() > 200 { let n = self.log.len() - 200; self.log.drain(0..n); }
    }
    pub fn reset(&mut self) {
        self.npc_x = 2; self.npc_y = 5; self.target_x = 8; self.target_y = 3; self.player_x = 5; self.player_y = 6;
        self.move_ticks_left = 0; self.jump_ttl = 0; self.balloons.clear(); self.npc_message.clear(); self.active_action.clear(); self.action_ttl = 0; self.say_count = 0;
        self.log.clear(); self.push_log("场景已重置");
    }
    /// saySth 开头触发：NPC 朝事件 7 持续移动（500ms 一拍，共 25 拍，到目标即停）
    pub fn trigger_say_movement(&mut self) -> bool {
        if self.npc_x == self.target_x && self.npc_y == self.target_y {
            self.push_log("saySth：NPC 已在事件 7 位置，无需移动");
            return false;
        }
        self.move_ticks_left = 25; self.move_ticks_total = 25;
        self.push_log("saySth：NPC 开始朝事件 7 移动（moveTowardCharacter($gameMap.event(7))，每 500ms 一次，最多 25 次）");
        true
    }
    pub fn step_toward_target(&mut self) -> bool {
        if self.npc_x == self.target_x && self.npc_y == self.target_y { return false; }
        // RMMZ 斜向：优先缩小 x，再缩小 y（moveTowardCharacter 每拍走一格）
        if self.npc_x < self.target_x { self.npc_x += 1; }
        else if self.npc_x > self.target_x { self.npc_x -= 1; }
        else if self.npc_y < self.target_y { self.npc_y += 1; }
        else if self.npc_y > self.target_y { self.npc_y -= 1; }
        true
    }
    pub fn move_straight(&mut self, dir: u8, steps: u32) {
        let mut moved = 0;
        for _ in 0..steps.max(1).min(12) {
            let (dx, dy) = match dir { 2 => (0, 1), 4 => (-1, 0), 6 => (1, 0), 8 => (0, -1), _ => (0, 0) };
            let nx = (self.npc_x + dx).clamp(0, 11); let ny = (self.npc_y + dy).clamp(0, 7);
            if nx != self.npc_x || ny != self.npc_y { self.npc_x = nx; self.npc_y = ny; moved += 1; }
        }
        self.push_log(&format!("npc.moveStraight({})：移动 {} 格到 ({},{})", dir, moved, self.npc_x, self.npc_y));
    }
    pub fn move_toward_player(&mut self) {
        if self.npc_x < self.player_x { self.npc_x += 1; } else if self.npc_x > self.player_x { self.npc_x -= 1; }
        else if self.npc_y < self.player_y { self.npc_y += 1; } else if self.npc_y > self.player_y { self.npc_y -= 1; }
        self.push_log(&format!("npc.moveTowardCharacter($gamePlayer)：移动到 ({},{})", self.npc_x, self.npc_y));
    }
    pub fn jump(&mut self, player: bool) {
        if player { self.player_y = (self.player_y - 1).clamp(0, 7); self.push_log("$gamePlayer.jump(0, 0)：原地跳了一下（预览中下落一格）"); }
        else { self.jump_ttl = 8; self.push_log("npc.jump(0, 0)：原地跳起"); }
    }
    pub fn request_balloon(&mut self, id: u8, player: bool) {
        let id = id.clamp(1, 10);
        self.balloons.retain(|b| b.target_is_player != player);
        self.balloons.push(Balloon { id, target_is_player: player, ttl: 12 });
        let (_, name) = BALLOON_NAMES[(id - 1) as usize];
        self.push_log(&format!("{}.requestBalloon({})：气泡「{}」{}", if player { "$gamePlayer" } else { "npc" }, id, name, balloon_glyph(id)));
    }
    /// 上游 test.js 对 next_action 的反应：玩家气泡 3；同时把动作名记录为进行中动作。
    pub fn apply_next_actions(&mut self, actions: &[String], balloon: bool) {
        if actions.is_empty() { return; }
        self.active_action = actions.join(" + ");
        self.action_ttl = 20;
        self.push_log(&format!("解析到 next_action={:?}（NPC 不展示选项，进入动作表现）", actions));
        for a in actions {
            if a.contains("钓鱼") { self.push_log("动作「钓鱼」：NPC 前往河边抛出鱼竿（预览）"); }
            else if a.contains("唱") { self.push_log("动作「唱首歌」：NPC 开始唱歌（预览）"); }
            else { self.push_log(&format!("动作「{}」：未在内置动作表中，仅作提示", a)); }
        }
        if balloon { self.request_balloon(3, true); }
    }
    /// 500ms 一拍
    pub fn tick(&mut self) {
        if self.jump_ttl > 0 { self.jump_ttl -= 1; }
        self.balloons.retain_mut(|b| { if b.ttl > 0 { b.ttl -= 1; } b.ttl > 0 });
        if self.action_ttl > 0 { self.action_ttl -= 1; if self.action_ttl == 0 { self.active_action.clear(); } }
        if self.move_ticks_left > 0 {
            let done = self.move_ticks_total - self.move_ticks_left + 1;
            if self.step_toward_target() {
                self.push_log(&format!("第 {}/{} 拍：NPC 移动到 ({},{})", done, self.move_ticks_total, self.npc_x, self.npc_y));
            } else {
                self.push_log(&format!("第 {}/{} 拍：NPC 已到达事件 7，停止移动", done, self.move_ticks_total));
                self.move_ticks_left = 0;
                return;
            }
            self.move_ticks_left -= 1;
            if self.move_ticks_left == 0 { self.push_log("25 次移动执行完毕，clearInterval"); }
        }
    }
    pub fn balloon_for(&self, player: bool) -> Option<u8> { self.balloons.iter().find(|b| b.target_is_player == player).map(|b| b.id) }
}
