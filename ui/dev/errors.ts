import type { CertificateFlaw, ErrorPage, PageProblem } from '../src/protocol.ts';
import { createState } from './sample.ts';

declare const errorPage: { show: (page: ErrorPage, style: string) => void };

const CODES: Partial<Record<PageProblem['type'], string>> = {
  offline: 'ERR_INTERNET_DISCONNECTED',
  notFound: 'DNS_PROBE_FINISHED_NXDOMAIN',
  noAnswer: 'ERR_CONNECTION_TIMED_OUT',
  certificate: 'ERR_CERT_DATE_INVALID',
  status: 'HTTP ERROR 503',
};

/** Reads options such as `?error=certificate&flaw=expired&strict` or `?error=status&status=404`. */
function createPage(options: URLSearchParams): ErrorPage {
  const type = (options.get('error') ?? 'offline') as PageProblem['type'];
  const flaw = { type: options.get('flaw') ?? 'expired', since: Date.UTC(2026, 11, 20) };
  const problem = {
    type,
    status: Number(options.get('status') ?? '503'),
    flaw: flaw as CertificateFlaw,
    canContinue: !options.has('strict'),
  } as PageProblem;
  return {
    appearance: createState(options).appearance,
    website: options.get('site') ?? 'www.railguide.example',
    title: '',
    problem,
    code: CODES[type] ?? '',
  };
}

const style = await (await fetch('error-page.css')).text();
errorPage.show(createPage(new URLSearchParams(location.search)), style.replaceAll('./', '/'));
