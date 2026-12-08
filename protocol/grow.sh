file="$1"
prev=$(stat -c %s "$file" 2>/dev/null || echo 0)

trap 'printf "\n"; exit 0' INT

while true; do
    sleep 1
    curr=$(stat -c %s "$file" 2>/dev/null || echo 0)
    diff=$((curr - prev))
    kb=$(awk "BEGIN {printf \"%.2f\", $diff / 1024}")
    printf "\r%s | méret: %d B | +%d B/s (+%s KB/s)\033[K" "$(date +%H:%M:%S)" "$curr" "$diff" "$kb"
    prev=$curr
done
