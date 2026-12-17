//! System information and temperature panels.

use crate::color::ColorResolver;
use crate::gpu::print_gpu;
use crate::lang::tr;
use std::fs;
use sysinfo::{Components, System};

pub fn print_temperature(resolver: &ColorResolver) {
    let p_color = resolver.get_color("primaria");
    let l_color = resolver.get_color("label");
    let reset = resolver.get_color("reset");

    // No sensors (or no access to them) still prints the panel.
    let list = Components::new_with_refreshed_list().ok();
    let components = list.as_deref().unwrap_or_default();
    let mut max_temp: Option<f32> = None;

    for component in components {
        let label = component.label().to_lowercase();
        // Common CPU sensors on Linux
        if label.contains("cpu")
            || label.contains("coretemp")
            || label.contains("k10temp")
            || label.contains("package")
            || label.contains("tctl")
            || label.contains("tdie")
        {
            let Some(temp) = component.temperature() else {
                continue;
            };
            max_temp = Some(max_temp.map_or(temp, |t| t.max(temp)));
        }
    }

    // Fallback: no sensor was recognised as the CPU one, so it is not labelled "CPU".
    let mut name = "CPU Temp";
    if max_temp.is_none() {
        name = "Temp";
        max_temp = components.iter().find_map(|c| c.temperature());
    }

    println!(
        "\n{}{}:{}",
        p_color,
        tr("Temperature Status", "Temperatura"),
        reset
    );
    if let Some(temp) = max_temp {
        let temp_color = if temp >= 75.0 {
            resolver.get_color("critical")
        } else if temp >= 60.0 {
            resolver.get_color("warn")
        } else {
            resolver.get_color("ok")
        };

        println!(
            "  {:<16} : {}{:.1}°C{}",
            format!("{}{}{}", l_color, name, reset),
            temp_color,
            temp,
            reset
        );
    } else {
        println!(
            "  {:<16} : {}",
            format!("{}{}{}", l_color, name, reset),
            tr("no sensor", "sem sensor")
        );
    }
}

pub fn print_system_info(sys: &System, resolver: &ColorResolver) {
    let p_color = resolver.get_color("primaria");
    let l_color = resolver.get_color("label");
    let n_color = resolver.get_color("numeros");
    let reset = resolver.get_color("reset");

    println!("\n{}{}:{}", p_color, tr("System Info", "Sistema"), reset);

    let distro = System::long_os_version().unwrap_or_else(|_| "Linux".to_string());
    let host = System::host_name().unwrap_or_else(|_| tr("Unknown", "Desconhecido").to_string());
    let kernel =
        System::kernel_version().unwrap_or_else(|_| tr("Unknown", "Desconhecido").to_string());

    println!(
        "  {:<16} : {}",
        format!("{}Distro{}", l_color, reset),
        distro
    );
    println!("  {:<16} : {}", format!("{}Host{}", l_color, reset), host);
    println!(
        "  {:<16} : {}",
        format!("{}Kernel{}", l_color, reset),
        kernel
    );

    let total_seconds = System::uptime().unwrap_or(0);
    let days = total_seconds / 86400;
    let hours = (total_seconds % 86400) / 3600;
    let minutes = (total_seconds % 3600) / 60;
    println!(
        "\n  {:<16} : {}{}{} {}, {}{}{} {}, {}{}{} {}",
        format!("{}{}{}", l_color, tr("Uptime", "Ligado há"), reset),
        n_color,
        days,
        reset,
        tr("days", "dias"),
        n_color,
        hours,
        reset,
        tr("hours", "horas"),
        n_color,
        minutes,
        reset,
        tr("minutes", "minutos")
    );

    let load = System::load_average().unwrap_or_default();
    println!(
        "  {:<16} : {}{:.2}{} (1m), {}{:.2}{} (5m), {}{:.2}{} (15m)",
        format!("{}{}{}", l_color, tr("Load", "Carga"), reset),
        n_color,
        load.one,
        reset,
        n_color,
        load.five,
        reset,
        n_color,
        load.fifteen,
        reset
    );
    println!(
        "\n  {:<16} : {}{}{} (total)",
        format!("{}{}{}", l_color, tr("Processes", "Processos"), reset),
        n_color,
        task_count(),
        reset
    );

    let brand = sys.cpus().first().map_or("", |cpu| cpu.brand());
    let cpu_model_string = brand.replace("Intel(R) Core(TM) ", "").replace(" CPU", "");
    let cpu_model = cpu_model_string.trim().to_string();
    // Physical cores
    let physical_cores = System::physical_core_count().unwrap_or(1);

    println!(
        "  {:<16} : {}{}{} ({} {})",
        format!("{}CPU{}", l_color, reset),
        n_color,
        cpu_model,
        reset,
        physical_cores,
        tr("cores", "núcleos")
    );

    // GPU
    print_gpu(resolver);

    let total_mem = sys.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
    let used_mem = sys.used_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
    let free_mem = sys.available_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
    println!(
        "  {:<16} : {}{:.1}Gi{} {}, {}{:.1}Gi{} {}, {}{:.1}Gi{} {}",
        format!("{}{}{}", l_color, tr("Memory", "Memória"), reset),
        n_color,
        used_mem,
        reset,
        tr("used", "em uso"),
        n_color,
        free_mem,
        reset,
        tr("avail", "livre"),
        n_color,
        total_mem,
        reset,
        tr("total", "total")
    );
}

/// Processes and threads, from the "running/total" field of /proc/loadavg.
fn task_count() -> usize {
    fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().nth(3)?.split('/').nth(1)?.parse().ok())
        .unwrap_or(0)
}
