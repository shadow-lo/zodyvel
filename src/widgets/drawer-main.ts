import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import Drawer from './Drawer.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Drawer, { target: document.getElementById('app')! });
