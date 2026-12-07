use crate::{Result, Settings};

pub const SERVICE: &str = "flame-csi-node.service";
pub const SOCKET: &str = "/run/flame-csi-node/csi.sock";
pub const VOLUME_ROOT: &str = "/var/lib/flame-csi-node";
pub const DOCKER: &str = "/usr/bin/docker";
const LOCAL_DOCKER: &str = "--host=unix:///var/run/docker.sock";
pub const HOST_TOOLS: [&str; 5] = [
    DOCKER,
    "/bin/sh",
    "/usr/bin/mount",
    "/usr/bin/mountpoint",
    "/usr/bin/timeout",
];

pub fn unit(settings: &Settings, image: &str) -> Result<String> {
    flame_api::validation::csi_image(image)?;
    Ok(format!(
        "{}[Unit]
Description=Flame NFS CSI node plugin
Wants=network-online.target
Requires=docker.service
After=docker.service network-online.target

[Service]
Type=exec
RuntimeDirectory=flame-csi-node
RuntimeDirectoryMode=0700
StateDirectory=flame-csi-node
StateDirectoryMode=0700
ExecStartPre=/bin/sh -ec 'if ! /usr/bin/mountpoint -q {VOLUME_ROOT}; then /usr/bin/mount --bind {VOLUME_ROOT} {VOLUME_ROOT}; fi; /usr/bin/mount --make-rshared {VOLUME_ROOT}'
ExecStartPre=/usr/bin/rm -f {SOCKET}
ExecStart={DOCKER} {LOCAL_DOCKER} run --rm --cidfile=/run/flame-csi-node/container.id --privileged --network=host --mount type=bind,src=/run/flame-csi-node,dst=/csi --mount type=bind,src={VOLUME_ROOT},dst={VOLUME_ROOT},bind-propagation=rshared {image} --endpoint=unix:///csi/csi.sock --nodeid=%H
ExecStartPost=/usr/bin/timeout 60 /bin/sh -ec 'until test -S {SOCKET}; do /usr/bin/sleep 1; done'
ExecStopPost=-/bin/sh -c 'if test -s /run/flame-csi-node/container.id; then {DOCKER} {LOCAL_DOCKER} rm -f \"$$(/usr/bin/cat /run/flame-csi-node/container.id)\"; fi'
Restart=on-failure
RestartSec=5s
TimeoutStopSec=20s

[Install]
WantedBy=multi-user.target
",
        settings.header()
    ))
}
