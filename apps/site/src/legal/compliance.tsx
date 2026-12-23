import { Collected } from './Collected';
import { Contact, mountLegal, REPO } from './page';

/** Why the Android app asks for each group of permissions (AndroidManifest.xml). */
const PERMISSIONS: readonly (readonly [string, string])[] = [
  ['Texts', 'read, receive and send texts from your computer'],
  ['Phone and call history', 'show, answer and make calls, and list recent ones'],
  ['Contacts', 'show names instead of numbers'],
  ['Notifications', 'show phone notifications on your computer, and Carrova’s own on the phone'],
  ['Camera', 'scan a pairing code'],
  ['Bluetooth', 'carry call audio to your computer'],
  ['Network and Wi-Fi', 'find and connect to your devices, and download updates'],
  ['Background use and start-up', 'stay linked while the app is closed'],
  ['Screen capture', 'share the phone’s screen when you agree'],
  ['Install apps', 'install a Carrova update you accepted'],
];

mountLegal(
  'Compliance',
  '23 December 2026',
  <>
    <p>
      This page sets out facts about Carrova for people who need to assess it. It is not legal
      advice. “We” means Pratyush Sharma, who runs Carrova as an individual developer in India.
    </p>
    <p>
      <strong>
        Carrova holds no compliance certification, such as SOC 2 or ISO/IEC 27001, and has had no
        independent security audit.
      </strong>
    </p>

    <h2>1. Personal data</h2>
    <Collected />

    <h2>2. Data protection laws</h2>
    <ul>
      <li>
        <strong>GDPR and UK GDPR:</strong> where they apply, we are the controller of the data
        listed under “Personal data we collect”. The <a href="./privacy.html">privacy policy</a>{' '}
        gives the legal basis, recipients, retention period and rights.
      </li>
      <li>
        <strong>India’s Digital Personal Data Protection Act, 2023:</strong> we are the data
        fiduciary for the same data. The main duties and rights in the Act are due to take effect on
        13 May 2027. We already accept requests and grievances at <Contact />.
      </li>
      <li>
        <strong>California’s CCPA:</strong> we do not meet its definition of a “business” (Civil
        Code section 1798.140(d)). We do not sell personal information or share it for cross-context
        behavioural advertising.
      </li>
      <li>
        <strong>Cookies:</strong> this website sets none. It stores one item in your browser, your
        theme choice, and only if you switch the theme.
      </li>
    </ul>

    <h2>3. Use by organisations</h2>
    <p>
      Data your organisation moves with Carrova passes between its own devices. We do not receive
      it, so we do not process it on your organisation’s behalf as a processor. Your organisation
      remains responsible for its own legal duties.
    </p>

    <h2>4. Encryption and export</h2>
    <ul>
      <li>
        <strong>Between devices:</strong> TLS 1.3 over QUIC. First-time pairing uses SPAKE2 with a
        short code.
      </li>
      <li>
        <strong>Exported files:</strong> XChaCha20-Poly1305, with a key derived from your passphrase
        using Argon2id.
      </li>
      <li>
        <strong>Updates to the list of supported apps:</strong> signed with Ed25519 and verified
        before use.
      </li>
    </ul>
    <p>
      Carrova contains encryption, and some countries restrict its import, export or use. We have
      not obtained an export classification for Carrova. You are responsible for following the rules
      that apply to you. The <a href={REPO}>source code</a> is public.
    </p>

    <h2>5. Android permissions</h2>
    <p>
      The Android app declares permissions for the purposes below. Android asks you before it grants
      access to texts, phone, contacts, camera, nearby devices or notifications. If you refuse, only
      the features that need that access are unavailable.
    </p>
    <ul>
      {PERMISSIONS.map(([name, why]) => (
        <li key={name}>
          <strong>{name}:</strong> {why}.
        </li>
      ))}
    </ul>

    <h2>6. Open-source licences</h2>
    <p>
      Carrova is under the <a href={`${REPO}/blob/main/LICENSE`}>Apache License 2.0</a>. See also
      the <a href={`${REPO}/blob/main/NOTICE`}>notice file</a> and the{' '}
      <a href={`${REPO}/blob/main/THIRD_PARTY_NOTICES.md`}>third-party notices</a> for the Linux
      desktop app.
    </p>

    <h2>7. Accessibility</h2>
    <p>
      Our target is level AA of WCAG 2.1. We have not had a formal accessibility audit and do not
      claim conformance. Report barriers to <Contact />.
    </p>

    <h2>8. Security reports</h2>
    <p>
      Please report security problems privately, as described in the{' '}
      <a href={`${REPO}/blob/main/SECURITY.md`}>security policy</a>. We aim to acknowledge them
      within 3 working days.
    </p>
  </>,
);
