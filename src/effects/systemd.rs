#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemdTag {
    Info,
    Ok,
    Stop,
    Final,
}

#[derive(Debug, Clone)]
pub struct SystemdLine {
    pub tag: SystemdTag,
    pub text: String,
}

pub fn distro_header(distro: &str) -> &'static str {
    match distro {
        "Winux OS" => "Winux OS 1.1 LTS (x86_64) — Native Rust GPU Engine",
        "Ubuntu 24.04" => "Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-generic x86_64)",
        "Fedora Workstation" => "Fedora Linux 41 (Workstation Edition) — shutdown target",
        "Debian GNU/Linux" => "Debian GNU/Linux 12 (bookworm) — halt sequence",
        _ => "Arch Linux 6.12.6-arch1-1 (tty1) — systemd shutdown",
    }
}

pub fn build_systemd_lines(
    distro: &str,
    action_label: &str,
    processes: &[String],
) -> Vec<SystemdLine> {
    let mut lines = vec![
        SystemdLine {
            tag: SystemdTag::Info,
            text: format!(":: {}", distro_header(distro)),
        },
        SystemdLine {
            tag: SystemdTag::Info,
            text: format!(":: Initiating target: {action_label}"),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped target Graphical Interface.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped target Multi-User System.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped Winux WGSL GPU Compositor.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped Winux Taskbar Acrylic Compositor.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped Hyprland DWM Border Manager.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped Rofi Global Hotkey Daemon.".to_string(),
        },
    ];

    for proc_name in processes.iter().take(7) {
        lines.push(SystemdLine {
            tag: SystemdTag::Stop,
            text: format!("Stopping process {proc_name}..."),
        });
        lines.push(SystemdLine {
            tag: SystemdTag::Ok,
            text: format!("Stopped {proc_name}."),
        });
    }

    lines.extend([
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Saved random seed and taskbar registry backup.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Closed D-Bus System Message Bus.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Stopped Network Manager.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Unmounted /mnt/windows/users.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Unmounted /tmp.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Reached target Unmount All Filesystems.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Reached target Late Shutdown Services.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Ok,
            text: "Reached target System Power Off.".to_string(),
        },
        SystemdLine {
            tag: SystemdTag::Final,
            text: format!("[  OK  ] reboot: {action_label}."),
        },
    ]);

    lines
}
