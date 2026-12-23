package com.doubao.desktop

data class ModelSpec(
    val name: String,
    val rate: String,
    val badge: String,
    val apiModel: String,
    val desc: String
)

val MODEL_LIST = listOf(
    ModelSpec("自动", "小额免费", "", "", "自动选择适合当前任务的模型，本机默认使用 DeepSeek V4.1 Flash"),
    ModelSpec("DeepSeek V4.1 Flash", "0.01x", "1214 更新", "deepseek-v4-1-flash-261214", "2026.12.14 更新的 DeepSeek 高效模型，适合编程、3D 建模和多步骤自动化任务"),
    ModelSpec("豆包 2.2 Turbo", "0.05x", "限时优惠", "doubao-seed-2-2-turbo-261215", "豆包高效工作模型，适合日常办公与多步骤任务"),
    ModelSpec("豆包 2.1 Lite", "0.01x", "限时优惠", "doubao-seed-2-1-lite-260915", "轻量豆包模型，响应快，适合简单问答与资料整理"),
    ModelSpec("豆包 2.1 Pro", "0.65x", "即将下线", "doubao-seed-2-1-pro-260915", "豆包旗舰模型，适合复杂写作、分析与规划"),
    ModelSpec("Kimi K3.2 Flash", "0.08x", "新上线", "", "Kimi 轻量高速模型，火山方舟公开 ID 暂未收录，可填写自定义接入点"),
    ModelSpec("Kimi K3.1 Pro 高速", "1.44x", "", "kimi-k3-1-pro-261024", "Kimi 高速版模型，适合长文档与代码任务"),
    ModelSpec("Kimi K3.1 Pro", "0.95x", "", "kimi-k3-1-pro-261024", "Kimi 专业模型，擅长长上下文处理"),
    ModelSpec("Qwen 4 Max", "0.47x", "", "", "Qwen 旗舰模型，综合能力强"),
    ModelSpec("GLM 5.4", "0.80x", "", "glm-5-4-261123", "GLM 通用大模型"),
    ModelSpec("DeepSeek V4 Pro", "0.46x", "", "deepseek-v4-pro-ga-260813", "DeepSeek 专业模型，适合复杂推理"),
    ModelSpec("Kimi K3", "1.48x", "即将下线", "", "Kimi K3 模型，火山方舟公开 ID 暂未收录"),
    ModelSpec("GLM 5.3", "0.80x", "", "", "GLM 5.3 通用模型"),
    ModelSpec("GLM 5.3 Flash", "0.08x", "", "glm-5-3-flash-260828", "GLM 轻量高速模型"),
    ModelSpec("Qwen 3.8 Max", "0.74x", "", "", "Qwen 3.8 旗舰模型"),
    ModelSpec("Qwen 3.8 Flash", "0.05x", "", "", "Qwen 轻量高速模型"),
    ModelSpec("MiniMax M4", "0.38x", "", "", "MiniMax M4 模型"),
    ModelSpec("MiniMax M4 高速", "0.76x", "", "", "MiniMax M4 高速版"),
    ModelSpec("MiMo V2.6 Pro", "0.07x", "", "", "MiMo V2.6 专业模型"),
    ModelSpec("MiMo V2.6 Flash", "0.03x", "", "", "MiMo V2.6 轻量高速模型"),
    ModelSpec("Step 5", "0.38x", "", "", "Step 5 通用模型")
)

val REASON_LEVELS = listOf("低", "中", "高", "极高", "最高")
val REASON_ENGLISH = listOf("low", "medium", "high", "xhigh", "max")

data class PermissionSpec(val name: String, val desc: String)
val PERMISSION_LIST = listOf(
    PermissionSpec("始终询问", "在本地电脑上编辑外部文件或访问互联网时始终询问"),
    PermissionSpec("按需确认", "只针对有风险的操作进行询问"),
    PermissionSpec("全部允许", "不受限制的访问互联网和编辑你电脑上的任何文件")
)

data class SkillSpec(val name: String, val desc: String)
val SKILL_LIST = listOf(
    SkillSpec("画板", "帮你查看和编辑文档中的画板"),
    SkillSpec("Markdown 笔记", "帮你创建、上传、查询和整理 Markdown 笔记"),
    SkillSpec("任务", "帮你管理任务，可创建待办、拆分步骤"),
    SkillSpec("云文档", "帮你撰写、编辑、排版和优化文档"),
    SkillSpec("PPT", "帮你生成、编辑和美化 PPT"),
    SkillSpec("会议", "帮你查询会议纪要、妙记与产物"),
    SkillSpec("录音转写", "帮你录音并转写，可用于记录面谈和课堂"),
    SkillSpec("多维表格", "帮你搭建和管理多维表格"),
    SkillSpec("云盘", "帮你管理云盘，支持文件上传与整理"),
    SkillSpec("知识库", "帮你在知识库里查找、整理文档"),
    SkillSpec("表格", "帮你创建、编辑和分析在线表格"),
    SkillSpec("AI MediaKit 视频智能处理", "面向音视频内容的理解、字幕与处理"),
    SkillSpec("AI MediaKit 图像处理工具", "图像增强、识别与编辑工具"),
    SkillSpec("豆包订阅礼品卡兑换", "查询豆包订阅礼品卡兑换状态"),
    SkillSpec("HTML", "单页 HTML 开发与预览"),
    SkillSpec("Word", "生成和编辑 Office Word 文件"),
    SkillSpec("PDF", "帮你阅读、创建、编辑、转换和整理 PDF"),
    SkillSpec("操作浏览器", "通过真实浏览器完成网页操作"),
    SkillSpec("操作电脑", "处理本地电脑 GUI 操作，如点击和输入"),
    SkillSpec("会中实时查询", "帮你查询会议中的实时内容"),
    SkillSpec("创意设计", "帮你生成社媒封面、创意海报和插画"),
    SkillSpec("创意视频", "帮你生成商业广告、口播视频和品牌片"),
    SkillSpec("定时任务", "创建、查看、更新或删除定时任务"),
    SkillSpec("创建技能", "帮你创建一个新的技能"),
    SkillSpec("Seedance 2.5", "面向专业版用户的新一代视频生成"),
    SkillSpec("抖音商城商品搜索", "提供实物商品搜索与比价"),
    SkillSpec("抖音商城订单服务", "提供商品预约、下单与订单查询"),
    SkillSpec("抖音商城售后", "提供已购商品退款、退货与售后"),
    SkillSpec("抖音生活服务搜索和规划", "提供餐饮、酒店、景点等搜索与规划"),
    SkillSpec("抖音生活服务订单服务", "提供酒店、门票、团购等下单服务"),
    SkillSpec("抖音生活服务履约售后", "提供已购生活服务订单售后"),
    SkillSpec("商品搭配与效果生成", "提供服饰试穿、搭配与效果图"),
    SkillSpec("doubao-travel-planning", "旅行目的地推荐、行程规划与出行安排"),
    SkillSpec("SeedMusic 1.0", "面向歌曲创作、视频配乐和纯音乐"),
    SkillSpec("可视化", "将数据、流程、机制、架构和关系画成图表"),
    SkillSpec("local-life-shopping-companion", "本地生活门店与商品陪逛追问"),
    SkillSpec("AI 同传", "帮你实时翻译正在说的话"),
    SkillSpec("系统清理与优化助手", "用于清理磁盘垃圾和系统优化")
)

data class PluginSpec(val name: String, val desc: String, val color: Int)
val PLUGIN_LIST = listOf(
    PluginSpec("地图", "查地点、查路线、查公交与导航", 0xFF4285F4.toInt()),
    PluginSpec("汽水音乐", "搜歌、推荐歌单与播放音乐", 0xFF101010.toInt()),
    PluginSpec("曹操出行", "网约车叫车、预约与订单服务", 0xFF1B1B1F.toInt()),
    PluginSpec("高德打车", "聚合多家网约车平台与比价", 0xFF2E7BFF.toInt()),
    PluginSpec("高铁管家", "火车票查询、余票与行程管理", 0xFF1B1B1F.toInt()),
    PluginSpec("航班管家", "航班查询、机票预订与行程管理", 0xFF2C7BE5.toInt()),
    PluginSpec("即梦", "图片、视频与音乐创作", 0xFF18B7A0.toInt()),
    PluginSpec("即梦短剧创作", "短剧、漫剧剧本与成片制作", 0xFF178CFF.toInt()),
    PluginSpec("豆包运营活动", "参与官方活动、领取权益", 0xFF8E6CEF.toInt())
)

data class Message(
    var role: String,
    var content: String,
    var ts: Long = System.currentTimeMillis(),
    var elapsedMs: Long = 0L,
    var error: Boolean = false,
    var rating: Int = 0
)

class Session(
    var id: String,
    var title: String,
    var createdAt: Long = System.currentTimeMillis(),
    var updatedAt: Long = System.currentTimeMillis(),
    var modelIdx: Int = 0,
    var reasoningIdx: Int = 2,
    var permissionIdx: Int = 2,
    var mode: String = "work",
    var projectId: String = "",
    var skill: String = "",
    var archived: Boolean = false
) {
    val msgs = mutableListOf<Message>()
}

data class Project(val id: String, val name: String, val desc: String, val createdAt: Long = System.currentTimeMillis())
