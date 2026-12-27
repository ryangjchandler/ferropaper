export interface PermissionRequest {
    request: string;
    hosts: { host: string; is_new: boolean }[];
    secrets: { name: string; host: string; is_new: boolean }[];
}

export function describePlugin(name: string): string {
    // An installed plugin is known by its repository, such as `someone/trains`...
    if (name.includes('/')) return name;

    const words = name.replaceAll('-', ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

export function PermissionList({ hosts, secrets }: PermissionRequest) {
    return (
        <ul className="flex list-disc flex-col gap-1.5 pl-5 wrap-anywhere">
            {hosts.map(({ host, is_new }) => (
                <li key={host}>
                    Contact <strong className="font-medium">{host}</strong>
                    {is_new && <NewBadge />}
                </li>
            ))}
            {secrets.map(({ name, host, is_new }) => (
                <li key={name}>
                    Send your <strong className="font-medium">{name}</strong> secret to{' '}
                    <strong className="font-medium">{host}</strong>
                    {is_new && <NewBadge />}
                </li>
            ))}
        </ul>
    );
}

function NewBadge() {
    return (
        <span className="ml-2 rounded-md bg-amber-100 px-1.5 py-0.5 text-xs font-medium text-amber-900 dark:bg-amber-900 dark:text-amber-100">
            New
        </span>
    );
}
