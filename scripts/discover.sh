# Embedded in the binary. Emit NUL-delimited source/address/secret records to Rust.
shopt -s extglob
trim() {
    REPLY=${1##+([[:space:]])}
    REPLY=${REPLY%%+([[:space:]])}
}

# Read plain and quoted single-line YAML scalars. Never execute profile text.
scalar() {
    local single="^'(([^']|'')*)'[[:space:]]*(#.*)?$"
    local double='^"([^"\\]*)"[[:space:]]*(#.*)?$'
    trim "$1"
    if [[ $REPLY =~ $single ]]; then
        REPLY=${BASH_REMATCH[1]//\'\'/\'}
    elif [[ $REPLY =~ $double ]]; then
        REPLY=${BASH_REMATCH[1]}
    elif [[ $REPLY == [\'\"\&\*\!\|\>\#]* ]]; then
        REPLY=''
    else
        REPLY=${REPLY%%[[:space:]]#*}
        trim "$REPLY"
    fi
}
default_socket=/tmp/verge/verge-mihomo.sock
listed_default=0
read_profile() {
    local line key socket='' http='' secret=''
    [[ -f $1 && -r $1 ]] || return 0
    while IFS= read -r line || [[ -n $line ]]; do
        key=${line%%:*}
        case $key in
            external-controller-unix|external-controller|secret)
                scalar "${line#*:}"
                case $key in
                    external-controller-unix) socket=$REPLY ;;
                    external-controller) http=$REPLY ;;
                    secret) secret=$REPLY ;;
                esac ;;
        esac
    done < "$1"
    if [[ $socket == /* ]]; then
        printf 'profile\0%s\0%s\0' "$socket" ''
        if [[ $socket == "$default_socket" ]]; then listed_default=1; fi
    fi
    if [[ -n $http ]]; then
        case $http in
            :*) http=127.0.0.1$http ;;
            0.0.0.0:*) http=127.0.0.1:${http##*:} ;;
            '[::]:'*) http=[::1]:${http##*:} ;;
        esac
        printf 'profile\0%s\0%s\0' "http://$http" "$secret"
    fi
}

config_dir=${XDG_CONFIG_HOME:-$HOME/.config}
data_dir=${XDG_DATA_HOME:-$HOME/.local/share}
read_profile "$data_dir/io.github.clash-verge-rev.clash-verge-rev/clash-verge.yaml"
read_profile "$config_dir/mihomo/config.yaml"
read_profile "$config_dir/clash/config.yaml"
if [[ $listed_default == 0 && -S $default_socket ]]; then
    printf 'fallback\0%s\0%s\0' "$default_socket" ''
fi
