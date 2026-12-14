use crate::{Result, Settings};

pub const SERVICE: &str = "flame-volume-node.service";
pub const SOCKET: &str = "/run/flame-volume-node/node.sock";
pub const VOLUME_ROOT: &str = "/var/lib/flame-volume-node";
const CTR: &str = "/usr/bin/ctr";
const CONTAINERD_SOCKET: &str = "/run/containerd/containerd.sock";
const NAMESPACE: &str = "flame-volumes";
const CONTAINER: &str = "flame-volume-node";
const REGISTRY_HOSTS: &str = "/etc/containerd/certs.d";
const DRIVER: &str = "/nfsplugin";
pub const START_TIMEOUT_SECS: u64 = 180;
pub const HOST_TOOLS: [&str; 6] = [
    CTR,
    "/bin/sh",
    "/usr/bin/grep",
    "/usr/bin/mount",
    "/usr/bin/mountpoint",
    "/usr/bin/timeout",
];

pub fn unit(settings: &Settings, image: &str) -> Result<String> {
    flame_api::validation::volume_image(image)?;
    let ctr = format!("{CTR} --address {CONTAINERD_SOCKET} --namespace {NAMESPACE}");
    let cleanup = format!(
        r#"tasks=$$({ctr} tasks ls -q); if echo "$$tasks" | /usr/bin/grep -Fxq {CONTAINER}; then {ctr} tasks rm --force {CONTAINER}; fi; containers=$$({ctr} containers ls -q); if echo "$$containers" | /usr/bin/grep -Fxq {CONTAINER}; then {ctr} containers rm {CONTAINER}; fi"#
    );
    Ok(format!(
        r#"{}[Unit]
Description=Flame NFS volume node
Wants=network-online.target
Requires=containerd.service
After=containerd.service network-online.target

[Service]
Type=exec
RuntimeDirectory=flame-volume-node
RuntimeDirectoryMode=0700
StateDirectory=flame-volume-node
StateDirectoryMode=0700
ExecStartPre=/bin/sh -ec '{cleanup}'
ExecStartPre=/bin/sh -ec 'images=$$({ctr} images ls -q); if ! echo "$$images" | /usr/bin/grep -Fxq -- {image}; then {ctr} images pull --hosts-dir {REGISTRY_HOSTS} {image}; fi'
ExecStartPre=/bin/sh -ec 'if ! /usr/bin/mountpoint -q {VOLUME_ROOT}; then /usr/bin/mount --bind {VOLUME_ROOT} {VOLUME_ROOT}; fi; /usr/bin/mount --make-rshared {VOLUME_ROOT}'
ExecStartPre=/usr/bin/rm -f {SOCKET}
ExecStart={ctr} run --rm --privileged --net-host --rootfs-propagation rshared --mount type=bind,src=/run/flame-volume-node,dst=/volume-driver,options=rbind --mount type=bind,src={VOLUME_ROOT},dst={VOLUME_ROOT},options=rbind:rshared {image} {CONTAINER} {DRIVER} --endpoint=unix:///volume-driver/node.sock --nodeid=%H
ExecStartPost=/usr/bin/timeout 60 /bin/sh -ec 'until test -S {SOCKET}; do /usr/bin/sleep 1; done'
ExecStop=-{ctr} tasks kill --signal SIGTERM {CONTAINER}
ExecStopPost=-/bin/sh -ec '{cleanup}'
Restart=on-failure
RestartSec=5s
TimeoutStartSec={START_TIMEOUT_SECS}
TimeoutStopSec=20s

[Install]
WantedBy=multi-user.target
"#,
        settings.header()
    ))
}
