fn main() {
    let report = filesort::desktop::inventory().expect("Desktop unavailable / 桌面不可用");
    let count = |state| report.items.iter().filter(|i| i.state == state).count();
    println!("Total / 总计 {}, public / 公共 {}, skipped / 跳过 {}, missing / 失效 {}, unverified / 未核实 {}",
        report.items.len(),report.items.iter().filter(|i|i.public).count(),report.skipped,count("broken"),count("unchecked"));
}
