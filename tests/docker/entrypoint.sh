#!/bin/sh
set -eu

# Generate SSH host keys if not already present
if [ ! -f /etc/ssh/ssh_host_ed25519_key ]; then
    ssh-keygen -A
fi

# Base sshd_config tuned for reproducible local integration testing
cat > /etc/ssh/sshd_config <<'EOF'
Port 22
AddressFamily any
ListenAddress 0.0.0.0
PermitRootLogin no
PasswordAuthentication yes
KbdInteractiveAuthentication yes
PubkeyAuthentication yes
AuthorizedKeysFile .ssh/authorized_keys
AllowTcpForwarding yes
GatewayPorts no
X11Forwarding no
PrintMotd no
UseDNS no
ClientAliveInterval 15
ClientAliveCountMax 3
EOF

if [ "${DISABLE_SFTP:-0}" = "1" ]; then
    echo "# SFTP deliberately disabled for degradation testing" >> /etc/ssh/sshd_config
else
    echo "Subsystem sftp /usr/lib/ssh/sftp-server" >> /etc/ssh/sshd_config
fi

# Install mounted public keys into testuser authorized_keys with strict permissions
mkdir -p /home/testuser/.ssh
: > /home/testuser/.ssh/authorized_keys
if [ -d /test-keys ]; then
    for pub in /test-keys/*.pub; do
        if [ -f "$pub" ]; then
            cat "$pub" >> /home/testuser/.ssh/authorized_keys
            echo "" >> /home/testuser/.ssh/authorized_keys
        fi
    done
fi
chown -R testuser:testuser /home/testuser/.ssh
chmod 700 /home/testuser/.ssh
chmod 600 /home/testuser/.ssh/authorized_keys

exec /usr/sbin/sshd -D -e
