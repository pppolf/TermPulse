FROM alpine:3.21

RUN apk add --no-cache \
    openssh \
    openssh-sftp-server \
    bash \
    coreutils \
    git \
    vim

# Create dev-only test user
RUN adduser -D -s /bin/bash testuser \
    && echo "testuser:testpass" | chpasswd

# Prepare test fixture directories and files
RUN mkdir -p "/srv/team docs/sub dir" \
    && echo "Hello from team docs" > "/srv/team docs/readme.txt" \
    && echo "Nested space dir" > "/srv/team docs/sub dir/notes.txt" \
    && mkdir -p "/srv/special'quote" \
    && echo "Quote path test" > "/srv/special'quote/file.txt" \
    && mkdir -p /srv/bigdir \
    && sh -c 'i=1; while [ $i -le 2000 ]; do printf "file %04d\n" "$i" > "/srv/bigdir/file_$(printf "%04d" "$i").txt"; i=$((i+1)); done' \
    && mkdir -p /srv/noperm \
    && echo "root only" > /srv/noperm/secret.txt \
    && chmod 700 /srv/noperm \
    && ln -s "/srv/team docs" /srv/symlink_docs \
    && mkdir -p /home/testuser/upload_test \
    && chown -R testuser:testuser "/srv/team docs" "/srv/special'quote" /srv/bigdir /home/testuser/upload_test

COPY entrypoint.sh /usr/local/bin/entrypoint.sh
COPY rotate-host-keys.sh /usr/local/bin/rotate-host-keys.sh
RUN sed -i 's/\r$//' /usr/local/bin/entrypoint.sh /usr/local/bin/rotate-host-keys.sh \
    && chmod +x /usr/local/bin/entrypoint.sh /usr/local/bin/rotate-host-keys.sh

EXPOSE 22
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
