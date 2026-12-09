import type { Component } from 'vue';
import Accordion from './Accordion.vue';
import Audio from './Audio.vue';
import Booking from './Booking.vue';
import Breadcrumb from './Breadcrumb.vue';
import Buttons from './Buttons.vue';
import Code from './Code.vue';
import Collection from './Collection.vue';
import ContactForm from './ContactForm.vue';
import Divider from './Divider.vue';
import Downloads from './Downloads.vue';
import FeatureCards from './FeatureCards.vue';
import Gallery from './Gallery.vue';
import Hero from './Hero.vue';
import Location from './Location.vue';
import Newsletter from './Newsletter.vue';
import Photo from './Photo.vue';
import Pricing from './Pricing.vue';
import RecordNav from './RecordNav.vue';
import RichText from './RichText.vue';
import Search from './Search.vue';
import Spacer from './Spacer.vue';
import Sponsors from './Sponsors.vue';
import Stats from './Stats.vue';
import Team from './Team.vue';
import Testimonials from './Testimonials.vue';
import TextImage from './TextImage.vue';
import Video from './Video.vue';

export const blockForms: Partial<Record<string, Component>> = {
    accordion: Accordion,
    audio: Audio,
    booking: Booking,
    breadcrumb: Breadcrumb,
    buttons: Buttons,
    code: Code,
    collection: Collection,
    'contact-form': ContactForm,
    divider: Divider,
    downloads: Downloads,
    'feature-cards': FeatureCards,
    gallery: Gallery,
    hero: Hero,
    location: Location,
    newsletter: Newsletter,
    photo: Photo,
    pricing: Pricing,
    'record-nav': RecordNav,
    'rich-text': RichText,
    search: Search,
    spacer: Spacer,
    sponsors: Sponsors,
    stats: Stats,
    team: Team,
    testimonials: Testimonials,
    'text-image': TextImage,
    video: Video,
};
