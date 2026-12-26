# Rotate a tunnel token

When a token may have leaked. It needs SSH until [#29](https://github.com/coltonb/lab/issues/29) is done.

## Before you start

[SSH](ssh.md) access to the VM.

## Steps

1. Rotate the token in the Cloudflare dashboard.
2. On the VM:

   ```sh
   read -rs TOKEN   # paste the new token, then Enter
   printf %s "$TOKEN" | sudo install -o 65532 -g 65532 -m 0400 /dev/stdin /etc/cloudflared/token
   unset TOKEN
   sudo docker restart lab-tunnel-cloudflared-1
   ```

## Verify

The VM's test page loads.

## If it fails

Copy the token again and repeat step 2. If the tunnel is down, use direct
[SSH](ssh.md).
