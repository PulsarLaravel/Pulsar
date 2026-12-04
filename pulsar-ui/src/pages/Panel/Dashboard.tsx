import PanelLayout from '@/layouts/PanelLayout';
import type { DashboardProps } from '@/protocol';

export default function Dashboard({ navigation }: DashboardProps) {
    return (
        <PanelLayout title="Dashboard">
            <p className="text-muted-foreground">
                {navigation.length > 0
                    ? 'Choose a resource from the sidebar.'
                    : 'There is nothing here for you yet.'}
            </p>
        </PanelLayout>
    );
}
