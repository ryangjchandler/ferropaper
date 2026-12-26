export function render() {
    return (
        <Column align="center" justify="center">
            <Text font="serif" size={300} lineHeight={0.8}>
                {date('now', '%H:%M')}
            </Text>
            <Text font="serif" size={64}>
                {date('now', '%A %-d %B')}
            </Text>
        </Column>
    );
}
