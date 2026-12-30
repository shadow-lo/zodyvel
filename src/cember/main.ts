import { mount } from 'svelte';
import './cember.css';
import Cember from './Cember.svelte';
import { watchLang } from '../lib/i18n/watch';

watchLang();
mount(Cember, { target: document.getElementById('app')! });
