//! Dò chất lượng phân loại: mỗi dòng vào là điểm, tiêu đề, link, cách nhau bằng ký tự \x1f.
use daily_news_core::topic;
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let mut p = line.splitn(3, '\u{1f}');
        let (points, title, url) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next());
        println!("{:11}{points:>5}  {title}  {:?}", topic::classify(title, url).label(), topic::names(title));
    }
}
