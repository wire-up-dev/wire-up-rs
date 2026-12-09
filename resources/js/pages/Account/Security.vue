<script setup lang="ts">
import AccessTokens, { type AccessTokenState } from '@/components/admin/AccessTokens.vue';
import Passkeys, { type PasskeyRow } from '@/components/admin/Passkeys.vue';
import TwoFactor, { type TwoFactorState } from '@/components/admin/TwoFactor.vue';
import { Callout, Separator } from '@/components/ui';
import AccountLayout from '@/layouts/AccountLayout.vue';

defineProps<{
    two_factor_missing: boolean;
    two_factor: TwoFactorState;
    passkeys: PasskeyRow[];
    tokens: AccessTokenState | null;
}>();
</script>

<template>
    <AccountLayout title="Security">
        <div class="space-y-10">
            <Callout
                v-if="two_factor_missing"
                icon="shield-exclamation"
                variant="warning"
                text="Staff need two-factor authentication. Turn it on below, or sign in with a passkey."
            />

            <TwoFactor :state="two_factor" />

            <Separator />

            <Passkeys :passkeys="passkeys" />

            <template v-if="tokens">
                <Separator />

                <AccessTokens :tokens="tokens" />
            </template>
        </div>
    </AccountLayout>
</template>
