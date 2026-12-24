<script setup lang="ts">
import { computed, ref } from 'vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import { containsWords } from '@/lib/words';
import {
    Accordion,
    AccordionContent,
    AccordionHeading,
    AccordionItem,
    Breadcrumbs,
    BreadcrumbsItem,
    Button,
    Card,
    Heading,
    Icon,
    Input,
    Subheading,
    Text,
} from '@/components/ui';
import type { IconName } from '@/components/ui/icons';

type Category = { key: string; label: string; icon: IconName };
type Faq = { category: string; question: string; answer: string };

const props = defineProps<{ categories: Category[]; faqs: Faq[]; topic: string }>();

const tones: Record<string, string> = {
    'getting-started': 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
    content: 'bg-sky-500/10 text-sky-600 dark:text-sky-400',
    messages: 'bg-teal-500/10 text-teal-600 dark:text-teal-400',
    shop: 'bg-indigo-500/10 text-indigo-600 dark:text-indigo-400',
    design: 'bg-violet-500/10 text-violet-600 dark:text-violet-400',
    users: 'bg-amber-500/10 text-amber-600 dark:text-amber-400',
    settings: 'bg-rose-500/10 text-rose-600 dark:text-rose-400',
};

const search = ref('');
const topic = ref(props.topic);

const categoryByKey = computed(() => new Map(props.categories.map((category) => [category.key, category])));

const results = computed(() => {
    const term = search.value.trim();

    return props.faqs.filter(
        (faq) =>
            (topic.value === 'all' || faq.category === topic.value) &&
            containsWords(`${faq.question} ${faq.answer}`, term),
    );
});
</script>

<template>
    <AdminLayout title="Help">
        <template #header>
            <Breadcrumbs>
                <BreadcrumbsItem>Help</BreadcrumbsItem>
            </Breadcrumbs>
        </template>

        <div class="mx-auto max-w-4xl space-y-8">
            <div>
                <Heading size="xl">Help & Support</Heading>
                <Subheading>Find answers to common questions about running your site.</Subheading>
            </div>

            <div class="space-y-4">
                <Input
                    v-model="search"
                    type="search"
                    icon="magnifying-glass"
                    aria-label="Search for answers"
                    placeholder="Search for answers…"
                    clearable
                />

                <div class="flex flex-wrap gap-2">
                    <Button
                        size="sm"
                        :variant="topic === 'all' ? 'primary' : 'filled'"
                        :aria-pressed="topic === 'all'"
                        @click="topic = 'all'"
                        >All Topics</Button
                    >
                    <Button
                        v-for="category in categories"
                        :key="category.key"
                        size="sm"
                        :variant="topic === category.key ? 'primary' : 'filled'"
                        :aria-pressed="topic === category.key"
                        @click="topic = category.key"
                        >{{ category.label }}</Button
                    >
                </div>
            </div>

            <Card v-if="results.length === 0" class="flex flex-col items-center gap-2 py-12 text-center">
                <Icon name="magnifying-glass" class="size-8 text-zinc-400" />
                <Heading>No results found</Heading>
                <Subheading>Try a different search or topic.</Subheading>
            </Card>

            <Accordion v-else transition>
                <AccordionItem v-for="faq in results" :key="faq.question">
                    <AccordionHeading>
                        <span class="flex items-center gap-3">
                            <span
                                :class="[
                                    'flex size-8 shrink-0 items-center justify-center rounded-lg',
                                    tones[faq.category],
                                ]"
                            >
                                <Icon
                                    :name="categoryByKey.get(faq.category)?.icon ?? 'question-mark-circle'"
                                    variant="micro"
                                    class="size-4"
                                />
                            </span>
                            <span>{{ faq.question }}</span>
                        </span>
                    </AccordionHeading>
                    <AccordionContent>
                        <div class="ps-11">
                            <Text>{{ faq.answer }}</Text>
                        </div>
                    </AccordionContent>
                </AccordionItem>
            </Accordion>
        </div>
    </AdminLayout>
</template>
