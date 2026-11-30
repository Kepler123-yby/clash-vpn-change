#!/bin/sh
set -eu
case " $* " in
    *" RegisteredStatusNotifierItems ")
        echo '{"type":"as","data":[":1.4/StatusNotifierItem"]}' ;;
    *" GetConnectionUnixProcessID s :1.4 ")
        printf '{"type":"u","data":[%s]}\n' "$MOCK_VERGE_PID" ;;
    *" :1.4 /StatusNotifierItem org.kde.StatusNotifierItem Menu ")
        echo '{"type":"o","data":"/MenuBar"}' ;;
    *" :1.4 /MenuBar com.canonical.dbusmenu GetLayout "*)
        read -r generation < generation
        if [ "$generation" = 3 ] && [ -f hold-rollback-confirmation ]; then exit 1; fi
        if [ -f count-layouts ]; then printf '.\n' >> layout-reads; fi
        if [ -f manual-before-click ]; then
            count=0
            if [ -f layouts ]; then read -r count < layouts; fi
            count=$((count + 1))
            printf '%s\n' "$count" > layouts
            if [ "$count" = 3 ]; then
                generation=2
                printf '2\n' > generation
            fi
        fi
        if [ -f manual-return ] && [ "$generation" = 3 ]; then
            count=0
            if [ -f trial-layouts ]; then read -r count < trial-layouts; fi
            count=$((count + 1))
            printf '%s\n' "$count" > trial-layouts
            if [ "$count" = 3 ]; then
                generation=4
                printf '4\n' > generation
            fi
        fi
        if [ -f query-glitch ] && [ "$generation" = 2 ] && [ ! -f glitch-seen ]; then
            : > glitch-seen
            exit 1
        fi
        read -r menu < "menu$generation"
        if [ -f manual-switch ]; then printf '2\n' > generation; fi
        printf '%s\n' "$menu" ;;
    *" :1.4 /MenuBar com.canonical.dbusmenu Event isvu "*" clicked i 0 0 ")
        read -r generation < generation
        case "$generation $*" in
            "1 "*" isvu 12 clicked i 0 0") active=2 ;;
            "2 "*" isvu 21 clicked i 0 0") active=1 ;;
            "2 "*" isvu 23 clicked i 0 0") active=3 ;;
            "3 "*" isvu 34 clicked i 0 0") active=4 ;;
            "4 "*" isvu 41 clicked i 0 0") active=1 ;;
            *) echo "Unknown profile ID for menu generation $generation" >&2; exit 1 ;;
        esac
        if [ -f debounce ]; then
            # /proc/uptime is monotonic and has centisecond precision on Linux.
            read -r uptime idle < /proc/uptime
            seconds=${uptime%.*}
            hundredths=${uptime#*.}
            now=$((seconds * 1000 + (1$hundredths - 100) * 10))
            previous=0
            if [ -f last-event ]; then read -r previous < last-event; fi
            printf '%s\n' "$now" >> event-times
            if [ "$((now - previous))" -lt 300 ]; then exit 0; fi
            printf '%s\n' "$now" > last-event
        fi
        if [ "$active" = 4 ] && [ -f slow-reload ]; then /bin/sleep 4; fi
        printf '%s\n' "$active" >> events
        printf '%s\n' "$((generation + 1))" > generation
        read -r addr < "address$active"
        printf 'external-controller: %s\n' "$addr" > "$MOCK_VERGE_CONFIG" ;;
    *) echo "Unexpected busctl arguments: $*" >&2; exit 1 ;;
esac
