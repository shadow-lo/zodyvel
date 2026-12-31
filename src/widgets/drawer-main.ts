import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import DrawerRoot from './DrawerRoot.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(DrawerRoot, { target: document.getElementById('app')! });
