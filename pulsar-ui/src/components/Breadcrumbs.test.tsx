import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import PanelLayout from '@/layouts/PanelLayout';
import ResourceDetail from '@/pages/Panel/ResourceDetail';
import type { ResourceDetailProps, SharedProps } from '@/protocol';
import { example, renderPage } from '@/test/renderPage';

afterEach(() => vi.restoreAllMocks());

function detailWithTrail(): ResourceDetailProps {
    return {
        ...example<ResourceDetailProps>('Panel/ResourceDetail'),
        breadcrumbs: [
            { label: 'Companies', href: '/admin/resources/companies' },
            { label: 'Acme Holdings', href: '/admin/resources/companies/1' },
            { label: 'FLT-0001', href: null },
        ],
    };
}

test('linked breadcrumbs render as links', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detailWithTrail());

    const trail = screen.getByRole('navigation', { name: 'Breadcrumb' });
    expect(within(trail).getByRole('link', { name: 'Companies' })).toHaveAttribute('href', '/admin/resources/companies');
    expect(within(trail).getByRole('link', { name: 'Acme Holdings' })).toHaveAttribute('href', '/admin/resources/companies/1');
});

test('the last breadcrumb is the current page', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detailWithTrail());

    const trail = screen.getByRole('navigation', { name: 'Breadcrumb' });
    expect(within(trail).getByText('FLT-0001')).toHaveAttribute('aria-current', 'page');
    expect(within(trail).queryByRole('link', { name: 'FLT-0001' })).not.toBeInTheDocument();
});

function Plain() {
    return <PanelLayout title="Tokens">body</PanelLayout>;
}

test('a page without breadcrumbs shows its title in the trail', () => {
    const shared = example<ResourceDetailProps>('Panel/ResourceDetail') as unknown as SharedProps;
    renderPage('Panel/Tokens', Plain, shared);

    const trail = screen.getByRole('navigation', { name: 'Breadcrumb' });
    expect(within(trail).getByText('Tokens')).toHaveAttribute('aria-current', 'page');
});

test('middle breadcrumbs collapse on narrower screens and the ends stay', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, detailWithTrail());

    const trail = screen.getByRole('navigation', { name: 'Breadcrumb' });
    expect(within(trail).getByRole('link', { name: 'Companies' })).not.toHaveClass('hidden');
    expect(within(trail).getByRole('link', { name: 'Acme Holdings' })).toHaveClass('hidden', '2xl:inline');
    expect(within(trail).getByText('FLT-0001')).not.toHaveClass('hidden');
    expect(within(trail).getByRole('button', { name: 'Show path' })).toHaveClass('2xl:hidden');
});

test('the collapsed path opens as a menu of the hidden crumbs', async () => {
    const props = detailWithTrail();
    renderPage('Panel/ResourceDetail', ResourceDetail, {
        ...props,
        breadcrumbs: [
            { label: 'Companies', href: '/admin/resources/companies' },
            { label: 'Acme Holdings', href: '/admin/resources/companies/1' },
            { label: 'Acme Loop Garage', href: '/admin/resources/locations/2' },
            { label: 'FLT-0001', href: null },
        ],
    });

    const trigger = within(screen.getByRole('navigation', { name: 'Breadcrumb' })).getByRole('button', { name: 'Show path' });
    trigger.focus();
    expect(trigger).toHaveFocus();
    await userEvent.keyboard('{Enter}');

    const path = await screen.findByRole('list', { name: 'Path' });
    const links = within(path).getAllByRole('link');
    expect(links.map((link) => [link.textContent, link.getAttribute('href')])).toEqual([
        ['Acme Holdings', '/admin/resources/companies/1'],
        ['Acme Loop Garage', '/admin/resources/locations/2'],
    ]);
});

test('a two-crumb trail has nothing to collapse', () => {
    renderPage('Panel/ResourceDetail', ResourceDetail, {
        ...detailWithTrail(),
        breadcrumbs: [
            { label: 'Companies', href: '/admin/resources/companies' },
            { label: 'FLT-0001', href: null },
        ],
    });

    expect(screen.queryByRole('button', { name: 'Show path' })).not.toBeInTheDocument();
});
