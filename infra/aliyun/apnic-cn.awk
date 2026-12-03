# Usage: awk -f apnic-cn.awk delegated-apnic-latest > cn-routes.conf
BEGIN { FS = "[|]" }

function ipv4_prefixes(ip, remaining, a, start, block, prefix) {
    split(ip, a, ".")
    start = ((a[1] * 256 + a[2]) * 256 + a[3]) * 256 + a[4]
    while (remaining > 0) {
        block = 1
        prefix = 32
        while (block * 2 <= remaining && start % (block * 2) == 0) {
            block *= 2
            prefix--
        }
        printf "%d.%d.%d.%d/%d CN;\n", int(start / 16777216), int(start / 65536) % 256, int(start / 256) % 256, start % 256, prefix
        start += block
        remaining -= block
    }
}

$1 == "apnic" && $2 == "CN" && ($7 == "allocated" || $7 == "assigned") {
    if ($3 == "ipv4" && $5 > 0) {
        ipv4_prefixes($4, $5 + 0)
        ipv4++
    } else if ($3 == "ipv6" && $5 > 0 && $5 <= 128) {
        printf "%s/%d CN;\n", $4, $5
        ipv6++
    }
}

# Detect truncated feeds before changing the live include.
END { if (ipv4 < 1000 || ipv6 < 100) exit 1 }
