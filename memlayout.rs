use ratatui::{
    backend::{Backend, CrosstermBackend},
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, KeyCode, KeyEventKind},
        execute,
        terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    },
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Widget},
    Frame, Terminal,
};
use std::{io, panic};

/// 表示一个内存区域（栈上的变量或堆上的数据）
struct MemoryBlock {
    /// 块的内容（如 "ptr", "meta", "T"）
    label: String,
    /// 子标签（显示在块下方的小字）
    sublabel: Option<String>,
    /// 位置和大小
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    /// 颜色
    color: Color,
    /// 是否绘制边框
    bordered: bool,
    /// 背景样式
    style: Style,
}

impl MemoryBlock {
    fn new(x: u16, y: u16, width: u16, height: u16, label: &str, color: Color) -> Self {
        Self {
            x,
            y,
            width,
            height,
            label: label.to_string(),
            sublabel: None,
            color,
            bordered: true,
            style: Style::default().fg(color),
        }
    }

    fn with_sublabel(mut self, sublabel: &str) -> Self {
        self.sublabel = Some(sublabel.to_string());
        self
    }

    fn without_border(mut self) -> Self {
        self.bordered = false;
        self
    }
}

/// 表示一个箭头连接
struct Arrow {
    start_x: u16,
    start_y: u16,
    end_x: u16,
    end_y: u16,
    style: Style,
}

impl Arrow {
    fn new(start_x: u16, start_y: u16, end_x: u16, end_y: u16) -> Self {
        Self {
            start_x,
            start_y,
            end_x,
            end_y,
            style: Style::default().fg(Color::DarkGray),
        }
    }
}

/// 完整的 Box 内存布局
struct BoxMemoryLayout {
    /// 标题
    title: String,
    /// 内存块列表
    blocks: Vec<MemoryBlock>,
    /// 箭头列表
    arrows: Vec<Arrow>,
    /// 文本标注
    annotations: Vec<(u16, u16, String, Color)>,
}

impl BoxMemoryLayout {
    fn new() -> Self {
        Self {
            title: "Box<T> 内存布局".to_string(),
            blocks: Vec::new(),
            arrows: Vec::new(),
            annotations: Vec::new(),
        }
    }

    /// 创建标准的 Box<T> 布局
    fn create_standard_box(offset_x: u16, offset_y: u16) -> Self {
        let mut layout = Self::new();

        // 1. 栈上的 Box 变量（包含 ptr 和 meta）
        layout.blocks.push(
            MemoryBlock::new(offset_x + 5, offset_y, 16, 5, "Box<T>", Color::Cyan)
                .with_sublabel("stack")
        );

        // ptr 部分
        layout.blocks.push(
            MemoryBlock::new(offset_x + 7, offset_y + 1, 6, 3, "ptr", Color::Yellow)
                .without_border()
        );
        layout.annotations.push((
            offset_x + 8,
            offset_y + 4,
            "pointer".to_string(),
            Color::DarkGray,
        ));

        // meta 部分（对于 Box，meta 可能是长度信息或其他元数据）
        layout.blocks.push(
            MemoryBlock::new(offset_x + 15, offset_y + 1, 6, 3, "meta", Color::Magenta)
                .without_border()
        );
        layout.annotations.push((
            offset_x + 16,
            offset_y + 4,
            "metadata".to_string(),
            Color::DarkGray,
        ));

        // 2. 堆上的数据
        layout.blocks.push(
            MemoryBlock::new(offset_x + 30, offset_y + 8, 12, 5, "T", Color::Green)
                .with_sublabel("heap")
        );

        // 在堆块内显示数据内容
        layout.annotations.push((
            offset_x + 34,
            offset_y + 10,
            "data".to_string(),
            Color::White,
        ));

        // 3. 箭头从 ptr 指向堆
        layout.arrows.push(Arrow::new(
            offset_x + 10, offset_y + 2,  // 从 ptr 位置
            offset_x + 35, offset_y + 8,  // 到堆块左上角
        ));

        // 添加一些额外的标注
        layout.annotations.push((
            offset_x + 20,
            offset_y + 5,
            "points to".to_string(),
            Color::DarkGray,
        ));

        layout
    }
}

impl Widget for BoxMemoryLayout {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        // 绘制所有内存块
        for block in self.blocks {
            // 绘制边框（如果需要）
            if block.bordered {
                // 上边框
                for x in block.x..block.x + block.width {
                    buf.get_mut(x, block.y).set_char(symbols::line::HORIZONTAL);
                }
                // 下边框
                for x in block.x..block.x + block.width {
                    buf.get_mut(x, block.y + block.height - 1).set_char(symbols::line::HORIZONTAL);
                }
                // 左边框
                for y in block.y..block.y + block.height {
                    buf.get_mut(block.x, y).set_char(symbols::line::VERTICAL);
                }
                // 右边框
                for y in block.y..block.y + block.height {
                    buf.get_mut(block.x + block.width - 1, y).set_char(symbols::line::VERTICAL);
                }
                // 四角
                buf.get_mut(block.x, block.y).set_char(symbols::line::TOP_LEFT);
                buf.get_mut(block.x + block.width - 1, block.y).set_char(symbols::line::TOP_RIGHT);
                buf.get_mut(block.x, block.y + block.height - 1).set_char(symbols::line::BOTTOM_LEFT);
                buf.get_mut(block.x + block.width - 1, block.y + block.height - 1).set_char(symbols::line::BOTTOM_RIGHT);
            }

            // 绘制主要标签
            let label_x = block.x + (block.width / 2) - (block.label.len() as u16 / 2);
            for (i, ch) in block.label.chars().enumerate() {
                let pos = label_x + i as u16;
                if pos < block.x + block.width - 1 {
                    buf.get_mut(pos, block.y + 1)
                        .set_char(ch)
                        .set_style(Style::default().fg(block.color).add_modifier(Modifier::BOLD));
                }
            }

            // 绘制子标签（如果有）
            if let Some(sublabel) = block.sublabel {
                let sub_x = block.x + (block.width / 2) - (sublabel.len() as u16 / 2);
                for (i, ch) in sublabel.chars().enumerate() {
                    let pos = sub_x + i as u16;
                    if pos < block.x + block.width - 1 {
                        buf.get_mut(pos, block.y + block.height - 2)
                            .set_char(ch)
                            .set_style(Style::default().fg(Color::DarkGray));
                    }
                }
            }
        }

        // 绘制所有箭头
        for arrow in self.arrows {
            // 绘制箭头主体（使用简单的 ASCII 箭头）
            let mid_x = (arrow.start_x + arrow.end_x) / 2;
            
            // 水平线段
            for x in arrow.start_x..=mid_x {
                if x < area.right() {
                    buf.get_mut(x, arrow.start_y)
                        .set_char(symbols::line::HORIZONTAL)
                        .set_style(arrow.style);
                }
            }
            
            // 垂直线段
            let start_y = if arrow.start_y < arrow.end_y { arrow.start_y } else { arrow.end_y };
            let end_y = if arrow.start_y < arrow.end_y { arrow.end_y } else { arrow.start_y };
            for y in start_y..=end_y {
                if y < area.bottom() {
                    buf.get_mut(mid_x, y)
                        .set_char(symbols::line::VERTICAL)
                        .set_style(arrow.style);
                }
            }
            
            // 水平线段到终点
            for x in mid_x..=arrow.end_x {
                if x < area.right() {
                    buf.get_mut(x, arrow.end_y)
                        .set_char(symbols::line::HORIZONTAL)
                        .set_style(arrow.style);
                }
            }
            
            // 箭头头部
            buf.get_mut(arrow.end_x, arrow.end_y)
                .set_char('→')
                .set_style(arrow.style);
            
            // 转角处使用特殊符号
            if arrow.start_y < arrow.end_y {
                buf.get_mut(mid_x, arrow.start_y)
                    .set_char(symbols::line::BOTTOM_RIGHT)
                    .set_style(arrow.style);
                buf.get_mut(mid_x, arrow.end_y)
                    .set_char(symbols::line::TOP_RIGHT)
                    .set_style(arrow.style);
            } else {
                buf.get_mut(mid_x, arrow.start_y)
                    .set_char(symbols::line::TOP_RIGHT)
                    .set_style(arrow.style);
                buf.get_mut(mid_x, arrow.end_y)
                    .set_char(symbols::line::BOTTOM_RIGHT)
                    .set_style(arrow.style);
            }
        }

        // 绘制所有标注
        for (x, y, text, color) in self.annotations {
            for (i, ch) in text.chars().enumerate() {
                let pos = x + i as u16;
                if pos < area.right() && y < area.bottom() {
                    buf.get_mut(pos, y)
                        .set_char(ch)
                        .set_style(Style::default().fg(color));
                }
            }
        }
    }
}

fn main() -> io::Result<()> {
    // 设置终端
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let panic_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        reset_terminal().unwrap();
        panic_hook(panic);
    }));

    let res = run_app(&mut terminal);

    reset_terminal()?;

    if let Err(err) = res {
        println!("{:?}", err);
    }

    Ok(())
}

fn reset_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(
        io::stdout(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>) -> io::Result<()> {
    loop {
        terminal.draw(|f| {
            let size = f.size();
            
            // 主布局
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .margin(2)
                .constraints([
                    Constraint::Length(3),  // 标题
                    Constraint::Length(20), // 布局图
                    Constraint::Length(8),  // 解释
                    Constraint::Min(0),     // 剩余空间
                ])
                .split(size);

            // 标题
            let title = Paragraph::new("📦 Box<T> 内存布局示意")
                .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::NONE));
            f.render_widget(title, chunks[0]);

            // 创建 Box 内存布局
            let box_layout = BoxMemoryLayout::create_standard_box(5, chunks[1].y);
            f.render_widget(box_layout, chunks[1]);

            // 解释区域
            let explanation = Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("Box<T> 内存布局说明:", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                ]),
                Line::from(vec![
                    Span::raw("• "),
                    Span::styled("ptr", Style::default().fg(Color::Yellow)),
                    Span::raw(": 指向堆上数据的指针 (8 bytes 在 64位系统上)"),
                ]),
                Line::from(vec![
                    Span::raw("• "),
                    Span::styled("meta", Style::default().fg(Color::Magenta)),
                    Span::raw(": 元数据 (对于 Box<T> 通常为 0 或长度信息)"),
                ]),
                Line::from(vec![
                    Span::raw("• "),
                    Span::styled("T", Style::default().fg(Color::Green)),
                    Span::raw(": 实际数据存储在堆上"),
                ]),
                Line::from(vec![
                    Span::raw("• "),
                    Span::styled("栈", Style::default().fg(Color::Cyan)),
                    Span::raw("上只存储指针和元数据，总大小固定"),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("按 'q' 退出", Style::default().fg(Color::Gray)),
                ]),
            ])
            .block(Block::default().borders(Borders::ALL).title("📖 解释"))
            .style(Style::default());
            f.render_widget(explanation, chunks[2]);
        })?;

        if event::poll(std::time::Duration::from_millis(100))? {
            if let event::Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press && key.code == KeyCode::Char('q') {
                    break;
                }
            }
        }
    }

    Ok(())
}