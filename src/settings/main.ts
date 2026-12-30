import { mount } from 'svelte';
import '../styles/base.css';
import './settings.css';
import Settings from './Settings.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Settings, { target: document.getElementById('app')! });
