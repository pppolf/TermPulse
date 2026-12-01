#!/bin/sh
set -eu

rm -f /etc/ssh/ssh_host_*_key /etc/ssh/ssh_host_*_key.pub
ssh-keygen -A
echo "Rotated host keys:"
for pub in /etc/ssh/ssh_host_*_key.pub; do
    ssh-keygen -lf "$pub" -E sha256
done

# Reload sshd (PID 1) so new host keys take effect immediately
kill -HUP 1
